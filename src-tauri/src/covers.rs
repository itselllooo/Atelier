//! Pictures at the size they're shown. The page asks for
//! `http://cover.localhost/<game id>/<kind>/<width>`; the first request
//! resizes the original with Windows' own image code and keeps the result on
//! disk, later ones read that file.
//!
//! - `cover`, `wide`, `hero` and `logo` are files on this PC.
//! - `photo/<n>`, `full/<n>` and `trailer/<n>` come from the game's details and
//!   are downloaded the first time.
//! - `shot/<key>` and `shotfull/<key>` are the user's own screenshots.
//! - `/preview/cover/<width>` is the picture just chosen in a dialog, and only
//!   that one: the page can't ask for any other file.
//!
//! Each group has one background thread that does one picture at a time, so
//! memory stays flat however fast the user scrolls, and a slow connection
//! never holds up the covers.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};

use atelier_core::library::{Artwork, artwork_key, text_key};
use atelier_core::{log, paths};
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager, UriSchemeResponder};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
    GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameEncode,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapInterpolationModeHighQualityCubic, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::StructuredStorage::IPropertyBag2;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::HSTRING;

use crate::commands::{DOWNLOADS, Database};
use crate::{details, net, screenshots};

/// The largest width kept: a full HD photo, or the picture on a game's page.
const MAX_WIDTH: u32 = 1920;

/// The picture chosen in a dialog.
static PREVIEW: Mutex<Option<String>> = Mutex::new(None);

pub fn set_preview(path: Option<&str>) {
    *PREVIEW.lock().unwrap_or_else(PoisonError::into_inner) = path.map(str::to_owned);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Picture {
    Preview,
    Art(i64, Artwork),
    Photo(i64, usize),
    FullPhoto(i64, usize),
    Trailer(i64, usize),
    Shot(i64, u64),
    FullShot(i64, u64),
}

impl Picture {
    /// Reads `/<owner>/<kind>/<width>` or `/<owner>/<kind>/<n>/<width>`.
    fn read(path: &str) -> Option<(Self, u32)> {
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        let (picture, width) = match parts.as_slice() {
            ["preview", "cover", width] => (Picture::Preview, width),
            [id, kind, width] => {
                let art = match *kind {
                    "cover" => Artwork::Cover,
                    "wide" => Artwork::Wide,
                    "hero" => Artwork::Hero,
                    "logo" => Artwork::Logo,
                    _ => return None,
                };
                (Picture::Art(id.parse().ok()?, art), width)
            }
            [id, kind @ ("shot" | "shotfull"), key, width] => {
                let (id, key) = (id.parse().ok()?, u64::from_str_radix(key, 16).ok()?);
                let picture = if *kind == "shot" {
                    Picture::Shot(id, key)
                } else {
                    Picture::FullShot(id, key)
                };
                (picture, width)
            }
            [id, kind, number, width] => {
                let (id, number) = (id.parse().ok()?, number.parse().ok()?);
                let picture = match *kind {
                    "photo" => Picture::Photo(id, number),
                    "full" => Picture::FullPhoto(id, number),
                    "trailer" => Picture::Trailer(id, number),
                    _ => return None,
                };
                (picture, width)
            }
            _ => return None,
        };
        // Rounded up, so nearby sizes share one file.
        let width: u32 = width.parse().ok()?;
        Some((picture, width.clamp(32, MAX_WIDTH).div_ceil(32) * 32))
    }

    fn name(self) -> String {
        match self {
            Picture::Preview => "preview".into(),
            Picture::Art(id, Artwork::Cover) => format!("{id}-cover"),
            Picture::Art(id, Artwork::Wide) => format!("{id}-wide"),
            Picture::Art(id, Artwork::Hero) => format!("{id}-hero"),
            Picture::Art(id, Artwork::Logo) => format!("{id}-logo"),
            Picture::Photo(id, n) => format!("{id}-photo{n}"),
            Picture::FullPhoto(id, n) => format!("{id}-full{n}"),
            Picture::Trailer(id, n) => format!("{id}-trailer{n}"),
            Picture::Shot(id, key) => format!("{id}-shot-{key:016x}"),
            Picture::FullShot(id, key) => format!("{id}-shot-{key:016x}-full"),
        }
    }

    /// The shape to crop to. `None` keeps the picture's own.
    fn aspect(self) -> Option<(u32, u32)> {
        match self {
            Picture::Preview | Picture::Art(_, Artwork::Cover) => Some((2, 3)),
            Picture::Art(_, Artwork::Wide) => Some((374, 175)),
            Picture::Photo(..) | Picture::Trailer(..) | Picture::Shot(..) => Some((16, 9)),
            Picture::Art(_, Artwork::Hero | Artwork::Logo)
            | Picture::FullPhoto(..)
            | Picture::FullShot(..) => None,
        }
    }

    /// Logos are see-through, which JPEG can't store.
    fn transparent(self) -> bool {
        matches!(self, Picture::Art(_, Artwork::Logo))
    }

    fn is_online(self) -> bool {
        matches!(
            self,
            Picture::Photo(..) | Picture::FullPhoto(..) | Picture::Trailer(..)
        )
    }

    /// The original file, downloaded first if needed.
    fn original(self, app: &AppHandle) -> Option<PathBuf> {
        let database = app.state::<Database>();
        let (id, number) = match self {
            Picture::Preview => {
                let preview = PREVIEW.lock().unwrap_or_else(PoisonError::into_inner);
                return preview.clone().map(PathBuf::from);
            }
            Picture::Art(id, kind) => {
                return database
                    .with(|store| store.artwork_source(id, kind))
                    .ok()
                    .flatten()
                    .map(PathBuf::from);
            }
            Picture::Shot(id, key) | Picture::FullShot(id, key) => {
                return screenshots::file(&database, id, &format!("{key:016x}"));
            }
            Picture::Photo(id, n) | Picture::FullPhoto(id, n) | Picture::Trailer(id, n) => (id, n),
        };
        let details = database
            .with(|store| store.details(id))
            .ok()
            .flatten()?
            .value?;
        let link = match self {
            Picture::FullPhoto(..) => &details.photos.get(number)?.full,
            Picture::Trailer(..) => &details.trailers.get(number)?.thumbnail,
            _ => &details.photos.get(number)?.thumbnail,
        };
        let name = format!("{}-{}", self.name(), text_key(link));
        let file = paths::downloads()?.join(format!("{name}.img"));
        if file.is_file() {
            return Some(file);
        }
        if !database
            .with(|store| store.flag(DOWNLOADS, true))
            .unwrap_or(false)
        {
            return None;
        }
        details::save(&name, &net::picture(link).ok()?).map(PathBuf::from)
    }
}

struct Job {
    app: AppHandle,
    picture: Picture,
    width: u32,
    responder: UriSchemeResponder,
}

pub fn serve(app: &AppHandle, request: &Request<Vec<u8>>, responder: UriSchemeResponder) {
    static ON_DISK: OnceLock<Sender<Job>> = OnceLock::new();
    static ONLINE: OnceLock<Sender<Job>> = OnceLock::new();
    let Some((picture, width)) = Picture::read(request.uri().path()) else {
        responder.respond(not_found());
        return;
    };
    let worker = if picture.is_online() {
        ONLINE.get_or_init(|| start_worker("photos"))
    } else {
        ON_DISK.get_or_init(|| start_worker("covers"))
    };
    let job = Job {
        app: app.clone(),
        picture,
        width,
        responder,
    };
    if let Err(failed) = worker.send(job) {
        failed.0.responder.respond(not_found());
    }
}

fn start_worker(name: &str) -> Sender<Job> {
    let (sender, jobs) = channel::<Job>();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            // SAFETY: this thread lives as long as the app, so COM stays
            // initialized for all of its work.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let factory: Option<IWICImagingFactory> =
                unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                    .ok();
            for job in jobs {
                let kind = if job.picture.transparent() {
                    "image/png"
                } else {
                    "image/jpeg"
                };
                let response = factory
                    .as_ref()
                    .and_then(|factory| resized(factory, &job))
                    .map_or_else(not_found, |bytes| {
                        Response::builder()
                            .header("Content-Type", kind)
                            // Not kept in WebView2's memory: the file is
                            // already on disk and quick to read again.
                            .header("Cache-Control", "no-store")
                            .body(bytes)
                            .unwrap_or_else(|_| not_found())
                    });
                job.responder.respond(response);
            }
        })
        .expect("a picture thread couldn't start");
    sender
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Vec::new())
        .expect("an empty response is always valid")
}

/// The picture for a job, from the cache or freshly made.
fn resized(factory: &IWICImagingFactory, job: &Job) -> Option<Vec<u8>> {
    let source = job.picture.original(&job.app)?;
    let cache = paths::cover_cache()?;
    let file = cache.join(format!(
        "{}-{}-{}.{}",
        job.picture.name(),
        job.width,
        artwork_key(&source.display().to_string()),
        if job.picture.transparent() {
            "png"
        } else {
            "jpg"
        }
    ));
    if let Ok(bytes) = std::fs::read(&file) {
        return Some(bytes);
    }
    std::fs::create_dir_all(&cache).ok()?;
    let partial = file.with_extension("part");
    match resize(factory, &source, &partial, job) {
        Ok(()) => {
            std::fs::rename(&partial, &file).ok()?;
            std::fs::read(&file).ok()
        }
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            log::write(&format!(
                "The picture {} couldn't be resized: {error}",
                source.display()
            ));
            None
        }
    }
}

/// Crops the picture to its shape around its center, scales it to the asked
/// width (never larger than the original), and saves it.
fn resize(
    factory: &IWICImagingFactory,
    source: &Path,
    target: &Path,
    job: &Job,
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

        let aspect = job
            .picture
            .aspect()
            .unwrap_or((source_width, source_height));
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

        let out_width = job.width.min(crop_width).max(1);
        let out_height = ((u64::from(out_width) * aspect_height / aspect_width) as u32).max(1);
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(
            &clipper,
            out_width,
            out_height,
            WICBitmapInterpolationModeHighQualityCubic,
        )?;
        let (container, pixels) = if job.picture.transparent() {
            (GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA)
        } else {
            (GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR)
        };
        let converter = factory.CreateFormatConverter()?;
        converter.Initialize(
            &scaler,
            &pixels,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(target.as_os_str()), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&container, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame_out: Option<IWICBitmapFrameEncode> = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder.CreateNewFrame(&mut frame_out, &mut options)?;
        let frame_out = frame_out.ok_or_else(windows::core::Error::empty)?;
        frame_out.Initialize(options.as_ref())?;
        frame_out.SetSize(out_width, out_height)?;
        let mut format = pixels;
        frame_out.SetPixelFormat(&mut format)?;
        frame_out.WriteSource(&converter, std::ptr::null())?;
        frame_out.Commit()?;
        encoder.Commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_picture_addresses() {
        assert_eq!(
            Picture::read("/7/cover/160"),
            Some((Picture::Art(7, Artwork::Cover), 160))
        );
        assert_eq!(
            Picture::read("/7/photo/3/301"),
            Some((Picture::Photo(7, 3), 320))
        );
        assert_eq!(
            Picture::read("/preview/cover/99999"),
            Some((Picture::Preview, 1920))
        );
        for wrong in [
            "/",
            "/7/cover",
            "/7/other/100",
            "/x/cover/100",
            "/7/photo/../100",
            "/preview/hero/100",
        ] {
            assert_eq!(Picture::read(wrong), None, "{wrong}");
        }
    }
}
