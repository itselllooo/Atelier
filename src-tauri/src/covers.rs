//! Artwork at the size it's shown. The page asks for
//! `http://cover.localhost/<game id>/<cover|wide>/<width>`; the first request
//! resizes the store's file with Windows' own image code and keeps the result
//! on disk, later ones read that file. Work happens on one background thread,
//! one picture at a time, so memory stays flat however fast the user scrolls.
//!
//! `/preview/cover/<width>` is the picture just chosen in the Add a game
//! dialog, and only that one: the page can't ask for any other file.

use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};

use atelier_core::library::{Artwork, artwork_key};
use atelier_core::{log, paths};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, UriSchemeResponder};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR,
    IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapInterpolationModeHighQualityCubic, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::IPropertyBag2;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::HSTRING;

use crate::commands::Database;

/// The largest width kept, enough for the widest card on a 4K screen.
const MAX_WIDTH: u32 = 1200;

/// The picture chosen in the Add a game dialog.
static PREVIEW: Mutex<Option<String>> = Mutex::new(None);

pub fn set_preview(path: Option<&str>) {
    *PREVIEW.lock().unwrap_or_else(PoisonError::into_inner) = path.map(str::to_owned);
}

struct Job {
    app: AppHandle,
    /// `None` for the preview.
    id: Option<i64>,
    kind: Artwork,
    width: u32,
    responder: UriSchemeResponder,
}

pub fn serve(app: &AppHandle, request: &Request<Vec<u8>>, responder: UriSchemeResponder) {
    let mut parts = request.uri().path().trim_matches('/').split('/');
    let id = match parts.next() {
        Some("preview") => Some(None),
        Some(id) => id.parse().ok().map(Some),
        None => None,
    };
    let kind = match parts.next() {
        Some("cover") => Some(Artwork::Cover),
        Some("wide") => Some(Artwork::Wide),
        _ => None,
    };
    let width = parts.next().and_then(|width| width.parse::<u32>().ok());
    let (Some(id), Some(kind), Some(width)) = (id, kind, width) else {
        responder.respond(not_found());
        return;
    };
    // Rounded up, so nearby sizes share one file.
    let width = width.clamp(32, MAX_WIDTH).div_ceil(32) * 32;
    let job = Job {
        app: app.clone(),
        id,
        kind,
        width,
        responder,
    };
    if let Err(failed) = worker().send(job) {
        failed.0.responder.respond(not_found());
    }
}

fn worker() -> &'static Sender<Job> {
    static WORKER: OnceLock<Sender<Job>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let (sender, jobs) = channel::<Job>();
        std::thread::Builder::new()
            .name("covers".into())
            .spawn(move || {
                // SAFETY: this thread lives as long as the app, so COM stays
                // initialized for all of its work.
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let factory: Option<IWICImagingFactory> = unsafe {
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                }
                .ok();
                for job in jobs {
                    let response = factory
                        .as_ref()
                        .and_then(|factory| picture(factory, &job))
                        .map_or_else(not_found, |bytes| {
                            Response::builder()
                                .header("Content-Type", "image/jpeg")
                                // Not kept in WebView2's memory: the file is
                                // already on disk and quick to read again.
                                .header("Cache-Control", "no-store")
                                .body(bytes)
                                .unwrap_or_else(|_| not_found())
                        });
                    job.responder.respond(response);
                }
            })
            .expect("the covers thread couldn't start");
        sender
    })
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Vec::new())
        .expect("an empty response is always valid")
}

/// The picture for a job, from the cache or freshly made.
fn picture(factory: &IWICImagingFactory, job: &Job) -> Option<Vec<u8>> {
    let source = match job.id {
        Some(id) => job
            .app
            .state::<Database>()
            .with(|store| store.artwork_source(id, job.kind))
            .ok()
            .flatten()?,
        None => PREVIEW
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?,
    };
    let kind = match job.kind {
        Artwork::Cover => "cover",
        Artwork::Wide => "wide",
    };
    let cache = paths::cover_cache()?;
    let owner = job
        .id
        .map_or_else(|| "preview".to_owned(), |id| id.to_string());
    let file = cache.join(format!(
        "{owner}-{kind}-{}-{}.jpg",
        job.width,
        artwork_key(&source)
    ));
    if let Ok(bytes) = std::fs::read(&file) {
        return Some(bytes);
    }
    std::fs::create_dir_all(&cache).ok()?;
    let aspect = match job.kind {
        Artwork::Cover => (2, 3),
        Artwork::Wide => (374, 175),
    };
    let partial = file.with_extension("part");
    match resize(factory, Path::new(&source), &partial, job.width, aspect) {
        Ok(()) => {
            std::fs::rename(&partial, &file).ok()?;
            std::fs::read(&file).ok()
        }
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            log::write(&format!(
                "The picture {source} couldn't be resized: {error}"
            ));
            None
        }
    }
}

/// Crops the picture to `aspect` around its center, scales it to `width`
/// (never larger than the original), and saves it as a JPEG.
fn resize(
    factory: &IWICImagingFactory,
    source: &Path,
    target: &Path,
    width: u32,
    aspect: (u32, u32),
) -> windows::core::Result<()> {
    // SAFETY: plain calls on COM objects created and kept in this function.
    unsafe {
        let decoder = factory.CreateDecoderFromFilename(
            &HSTRING::from(source.as_os_str()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut source_width, mut source_height) = (0u32, 0u32);
        frame.GetSize(&mut source_width, &mut source_height)?;

        let (aspect_width, aspect_height) = (u64::from(aspect.0), u64::from(aspect.1));
        let (crop_width, crop_height) =
            if u64::from(source_width) * aspect_height > u64::from(source_height) * aspect_width {
                (
                    (u64::from(source_height) * aspect_width / aspect_height) as u32,
                    source_height,
                )
            } else {
                (
                    source_width,
                    (u64::from(source_width) * aspect_height / aspect_width) as u32,
                )
            };
        let crop = WICRect {
            X: ((source_width - crop_width) / 2) as i32,
            Y: ((source_height - crop_height) / 2) as i32,
            Width: crop_width as i32,
            Height: crop_height as i32,
        };
        let clipper = factory.CreateBitmapClipper()?;
        clipper.Initialize(&frame, &crop)?;

        let out_width = width.min(crop_width).max(1);
        let out_height = ((u64::from(out_width) * aspect_height / aspect_width) as u32).max(1);
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &clipper,
            out_width,
            out_height,
            WICBitmapInterpolationModeHighQualityCubic,
        )?;
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &GUID_WICPixelFormat24bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(target.as_os_str()), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame_out: Option<IWICBitmapFrameEncode> = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder.CreateNewFrame(&mut frame_out, &mut options)?;
        let frame_out = frame_out.ok_or_else(windows::core::Error::empty)?;
        frame_out.Initialize(options.as_ref())?;
        frame_out.SetSize(out_width, out_height)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame_out.SetPixelFormat(&mut format)?;
        frame_out.WriteSource(&converter, std::ptr::null())?;
        frame_out.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}
