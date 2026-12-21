//! Files the user picks or drops: Windows' file picker, shortcuts, and the
//! name a program gives itself.

use std::path::{Path, PathBuf};

use serde::Serialize;
use windows::Win32::Foundation::HWND;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    IShellLinkW, SIGDN_FILESYSPATH, ShellLink,
};
use windows::core::{HSTRING, Interface, PCWSTR, w};

#[derive(Clone, Copy)]
pub enum Picker {
    Game,
    Picture,
    /// Where Steam is.
    Folder,
    /// A folder with games.
    Library,
}

/// Windows' own "Open" dialog, attached to `owner`. `None` if cancelled.
pub fn pick(owner: Option<HWND>, picker: Picker) -> Option<String> {
    let owner = owner.map(|window| window.0 as isize);
    // The dialog needs its own single-threaded COM apartment.
    std::thread::spawn(move || {
        with_com(|| unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let options = dialog.GetOptions().ok()?;
            match picker {
                Picker::Game => {
                    let types = [COMDLG_FILTERSPEC {
                        pszName: w!("Games and shortcuts"),
                        pszSpec: w!("*.exe;*.lnk;*.url"),
                    }];
                    dialog.SetFileTypes(&types).ok()?;
                    dialog.SetTitle(w!("Choose a game")).ok()?;
                    // Return the shortcut itself, so its name and options are kept.
                    dialog
                        .SetOptions(options | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS)
                        .ok()?;
                }
                Picker::Picture => {
                    let types = [COMDLG_FILTERSPEC {
                        pszName: w!("Pictures"),
                        pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp"),
                    }];
                    dialog.SetFileTypes(&types).ok()?;
                    dialog.SetTitle(w!("Choose a cover picture")).ok()?;
                    dialog.SetOptions(options | FOS_FORCEFILESYSTEM).ok()?;
                }
                Picker::Folder | Picker::Library => {
                    let title = if matches!(picker, Picker::Library) {
                        w!("Choose a folder with games")
                    } else {
                        w!("Choose the folder Steam is in")
                    };
                    dialog.SetTitle(title).ok()?;
                    dialog
                        .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                        .ok()?;
                }
            }
            dialog
                .Show(owner.map(|handle| HWND(handle as *mut _)))
                .ok()?;
            let item = dialog.GetResult().ok()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok();
            CoTaskMemFree(Some(name.0 as *const _));
            path
        })
    })
    .join()
    .ok()
    .flatten()
}

/// Runs `work` in a single-threaded COM apartment on this thread.
fn with_com<T>(work: impl FnOnce() -> Option<T>) -> Option<T> {
    // SAFETY: initialization is paired with the uninitialize below, on the
    // same thread.
    let initialized =
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let result = work();
    if initialized {
        unsafe { CoUninitialize() };
    }
    result
}

/// What adding a file would add.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameFile {
    /// A suggested name the user can change.
    pub name: String,
    /// The file that was picked, as the user would recognise it.
    pub file: String,
    /// The program or address that starts the game.
    pub target: String,
    pub args: Option<String>,
    pub working_dir: Option<String>,
}

/// Why a file can't be added, in words for the dialog.
#[derive(Debug, Clone, Serialize)]
pub struct FileProblem {
    pub title: String,
    pub detail: String,
}

impl FileProblem {
    pub fn new(title: &str, detail: &str) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

pub fn inspect(path: &Path) -> Result<GameFile, FileProblem> {
    let file_name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let not_a_game = || {
        FileProblem::new(
            &format!("{file_name} is not a game file"),
            "Choose a file that ends in .exe, .lnk or .url.",
        )
    };
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .ok_or_else(not_a_game)?;
    if !matches!(extension.as_str(), "exe" | "lnk" | "url") {
        return Err(not_a_game());
    }
    if !path.is_file() {
        return Err(FileProblem::new(
            &format!("{file_name} wasn’t found"),
            "It may have been moved or deleted. Choose it again.",
        ));
    }
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let shown = path.display().to_string();

    match extension.as_str() {
        "exe" => Ok(GameFile {
            name: program_name(path),
            file: shown.clone(),
            target: shown,
            args: None,
            working_dir: path.parent().map(|dir| dir.display().to_string()),
        }),
        "lnk" => {
            let link = read_shortcut(path).ok_or_else(|| {
                FileProblem::new(
                    &format!("{file_name} can’t be read"),
                    "The shortcut may be broken. Choose the game’s .exe instead.",
                )
            })?;
            let program = Path::new(&link.target);
            let points_to_program = program
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
            if !points_to_program || !program.is_file() {
                return Err(FileProblem::new(
                    &format!("{file_name} doesn’t open a program"),
                    "Choose the game’s .exe instead.",
                ));
            }
            Ok(GameFile {
                name: stem,
                file: shown,
                working_dir: link
                    .working_dir
                    .or_else(|| program.parent().map(|dir| dir.display().to_string())),
                target: link.target,
                args: link.args,
            })
        }
        _ => {
            let address = read_internet_shortcut(path)
                .filter(|address| atelier_core::detect::is_address(address))
                .ok_or_else(|| {
                    FileProblem::new(
                        &format!("{file_name} doesn’t open a game"),
                        "Choose a shortcut a store made, or the game’s .exe.",
                    )
                })?;
            Ok(GameFile {
                name: stem,
                file: shown,
                target: address,
                args: None,
                working_dir: None,
            })
        }
    }
}

struct Shortcut {
    target: String,
    args: Option<String>,
    working_dir: Option<String>,
}

fn read_shortcut(path: &Path) -> Option<Shortcut> {
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        with_com(|| unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            link.cast::<IPersistFile>()
                .ok()?
                .Load(&HSTRING::from(path.as_os_str()), STGM_READ)
                .ok()?;
            let mut buffer = vec![0u16; 2048];
            let text = |buffer: &[u16]| {
                let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                Some(String::from_utf16_lossy(&buffer[..end]))
                    .filter(|text| !text.trim().is_empty())
            };
            link.GetPath(&mut buffer, std::ptr::null_mut(), 0).ok()?;
            let target = text(&buffer)?;
            buffer.fill(0);
            let args = link
                .GetArguments(&mut buffer)
                .ok()
                .and_then(|()| text(&buffer));
            buffer.fill(0);
            let working_dir = link
                .GetWorkingDirectory(&mut buffer)
                .ok()
                .and_then(|()| text(&buffer));
            Some(Shortcut {
                target,
                args,
                working_dir,
            })
        })
    })
    .join()
    .ok()
    .flatten()
}

/// The `URL=` line of a `.url` file.
fn read_internet_shortcut(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    String::from_utf8_lossy(&bytes).lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case("URL")
            .then(|| value.trim().to_owned())
    })
}

/// A name for a program: the product name it gives itself, unless that's an
/// engine's name, else its folder or file name.
fn program_name(path: &Path) -> String {
    let generic = |name: &str| {
        let lower = name.to_lowercase();
        lower.is_empty()
            || [
                "unity",
                "unreal",
                "bootstrap",
                "launcher",
                "crash",
                "setup",
                "windows",
                "microsoft",
            ]
            .iter()
            .any(|word| lower.contains(word))
            || matches!(lower.as_str(), "game" | "application" | "app" | "main")
    };
    for key in ["ProductName", "FileDescription"] {
        if let Some(name) = version_text(path, key).filter(|name| !generic(name)) {
            return name;
        }
    }
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = path
        .parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned());
    let name = match folder {
        Some(folder) if generic(&stem) || stem.len() <= 3 => folder,
        _ => stem,
    };
    capitalized(&name.replace(['_', '-'], " "))
}

fn capitalized(text: &str) -> String {
    let mut chars = text.trim().chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A text value from a program's version information, like its product name.
fn version_text(path: &Path, key: &str) -> Option<String> {
    let file = HSTRING::from(path.as_os_str());
    // SAFETY: the buffer is the size Windows asked for, and the pointers
    // VerQueryValueW returns point inside it.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).ok()?;

        let mut pointer = std::ptr::null_mut();
        let mut length = 0u32;
        let languages: Vec<(u16, u16)> = if VerQueryValueW(
            data.as_ptr().cast(),
            w!("\\VarFileInfo\\Translation"),
            &mut pointer,
            &mut length,
        )
        .as_bool()
            && !pointer.is_null()
        {
            let pairs = std::slice::from_raw_parts(pointer as *const u16, length as usize / 2);
            pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[language, codepage]| (language, codepage))
                .collect()
        } else {
            Vec::new()
        };
        // US English with Unicode is the usual fallback when there's no list.
        for (language, codepage) in languages.into_iter().chain([(0x0409, 0x04B0)]) {
            let query = HSTRING::from(format!(
                "\\StringFileInfo\\{language:04x}{codepage:04x}\\{key}"
            ));
            let mut pointer = std::ptr::null_mut();
            let mut length = 0u32;
            if VerQueryValueW(
                data.as_ptr().cast(),
                PCWSTR(query.as_ptr()),
                &mut pointer,
                &mut length,
            )
            .as_bool()
                && !pointer.is_null()
                && length > 0
            {
                let text = std::slice::from_raw_parts(pointer as *const u16, length as usize);
                let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
                let value = String::from_utf16_lossy(&text[..end]).trim().to_owned();
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
        None
    }
}

/// Where a program lives, used to notice when it starts.
pub fn program_folder(target: &str) -> Option<PathBuf> {
    let path = Path::new(target);
    path.is_file()
        .then(|| path.parent().map(Path::to_path_buf))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atelier-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn refuses_files_that_are_not_games() {
        let notes = temp("notes.txt");
        std::fs::write(&notes, "hello").unwrap();
        let problem = inspect(&notes).unwrap_err();
        assert_eq!(problem.title, "notes.txt is not a game file");
        assert!(
            inspect(&temp("missing.exe"))
                .unwrap_err()
                .title
                .contains("wasn’t found")
        );
    }

    #[test]
    fn reads_a_program_and_its_name() {
        // Windows' own Notepad has version information.
        let windows = std::env::var("SystemRoot").unwrap();
        let notepad = Path::new(&windows).join("System32").join("notepad.exe");
        let file = inspect(&notepad).unwrap();
        assert_eq!(file.target, notepad.display().to_string());
        assert!(
            !file.name.is_empty() && !file.name.ends_with(".exe"),
            "{}",
            file.name
        );
    }

    #[test]
    fn reads_internet_shortcuts() {
        let link = temp("Paper Lanterns.url");
        std::fs::write(
            &link,
            "[InternetShortcut]\r\nIDList=\r\nURL=steam://rungameid/1000010\r\n",
        )
        .unwrap();
        let file = inspect(&link).unwrap();
        assert_eq!(file.name, "Paper Lanterns");
        assert_eq!(file.target, "steam://rungameid/1000010");

        let website = temp("News.url");
        std::fs::write(&website, "[InternetShortcut]\nURL=notaurl\n").unwrap();
        assert!(inspect(&website).is_err());
    }

    #[test]
    fn names_programs_with_engine_names_after_their_folder() {
        assert_eq!(capitalized("tidewater"), "Tidewater");
        assert_eq!(capitalized("  ünder"), "Ünder");
    }
}
