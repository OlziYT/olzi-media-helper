#[path = "mcp_clients.rs"]
mod clients;
#[cfg(windows)]
#[path = "settings_windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "settings_unix.rs"]
mod platform;
#[path = "settings_ui.rs"]
mod ui;

#[cfg(windows)]
pub use platform::{due, record_check, updates};
pub use platform::{language, mcp_enabled};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{Mutex, OnceLock},
};
const LANGS: [&str; 8] = ["", "en", "fr", "es", "pt", "it", "de", "id"];
const HOURS: [u32; 3] = [6, 24, 168];
static WINDOW: Mutex<Option<ChildStdin>> = Mutex::new(None);

fn locale_index(tag: &str) -> Option<usize> {
    let code = tag.split(['-', '_', '.', '@']).next()?;
    LANGS
        .iter()
        .position(|lang| lang.eq_ignore_ascii_case(code))
        .filter(|&i| i > 0)
}
fn system_language() -> usize {
    static AUTO: OnceLock<usize> = OnceLock::new();
    *AUTO.get_or_init(|| {
        sys_locale::get_locales()
            .find_map(|s| locale_index(&s))
            .unwrap_or(1)
    })
}
pub fn label(language: usize, key: &str) -> &'static str {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    let data = DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../packaging/languages.json")).unwrap_or_default()
    });
    let code = match LANGS.get(language).copied().unwrap_or("") {
        "" => LANGS[system_language()],
        code => code,
    };
    data[code][key]
        .as_str()
        .or_else(|| data["en"][key].as_str())
        .unwrap_or("olzi Media Helper")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Updates {
    pub automatic: bool,
    pub beta: bool,
    pub hours: u32,
}

fn signed(preview: bool) -> bool {
    #[cfg(windows)]
    {
        crate::update::key(preview).is_some()
    }
    #[cfg(not(windows))]
    {
        let _ = preview;
        false
    }
}

fn folder_path(folder: &str) -> io::Result<PathBuf> {
    if folder.is_empty() {
        return crate::default_download_dir().ok_or_else(|| io::Error::other("Missing Downloads"));
    }
    if !Path::new(folder).is_absolute() || folder.chars().any(char::is_control) {
        return Err(io::Error::other("Invalid download folder"));
    }
    Ok(PathBuf::from(folder))
}

pub fn download_dir(preview: bool) -> io::Result<PathBuf> {
    folder_path(&platform::folder(preview)?)
}

fn validate_folder(folder: &str) -> io::Result<()> {
    if !folder.is_empty() {
        let path = folder_path(folder)?;
        tempfile::Builder::new()
            .prefix(".olzi-media-")
            .tempdir_in(path)?
            .close()?;
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Preferences {
    language: usize,
    login: bool,
    mcp: bool,
    folder: String,
    updates: Updates,
}
impl Preferences {
    fn load(preview: bool) -> io::Result<Self> {
        Ok(Self {
            language: language(preview),
            login: platform::login_enabled(preview),
            mcp: mcp_enabled(preview),
            folder: platform::folder(preview)?,
            updates: platform::updates(preview),
        })
    }
    fn save(&self, preview: bool) -> Result<(), &'static str> {
        if self.language >= LANGS.len()
            || !HOURS.contains(&self.updates.hours)
            || (self.updates.automatic && !signed(preview))
        {
            return Err("failed");
        }
        // An unplugged drive must not prevent disabling MCP.
        if self.folder != platform::folder(preview).map_err(|_| "failed")? {
            validate_folder(&self.folder).map_err(|_| "folderError")?;
        }
        platform::save(preview, self).map_err(|_| "failed")
    }
}

// OpenGL, fonts and the window event loop live only in the short-lived child.
// The private pipes carry focus and update messages. No HTTP settings endpoint.
pub fn focus() {
    if let Ok(mut window) = WINDOW.try_lock()
        && let Some(input) = window.as_mut()
    {
        let _ = input.write_all(b"F");
    }
}
pub fn open(app: &crate::Shared, finished: impl FnOnce() + Send + 'static) {
    let mut work = app.work.blocking_lock();
    if work.stopping {
        return;
    }
    if work.settings_open {
        drop(work);
        focus();
        return;
    }
    work.settings_open = true;
    let app = app.clone();
    let result = std::thread::Builder::new()
        .name("settings".into())
        .spawn(move || {
            let flag = if app.local_desktop {
                "--settings-preview"
            } else {
                "--settings"
            };
            let child = std::env::current_exe().and_then(|exe| {
                let mut cmd = Command::new(exe);
                #[cfg(windows)]
                cmd.stdout(Stdio::piped());
                cmd.args([flag, "--from-tray"])
                    .stdin(Stdio::piped())
                    .spawn()
            });
            let shown = child.and_then(|mut process| {
                *WINDOW.lock().unwrap() = process.stdin.take();
                #[cfg(windows)]
                let updating = handle_requests(&app, &mut process);
                let status = process.wait();
                *WINDOW.lock().unwrap() = None;
                #[cfg(windows)]
                if updating {
                    app.stop.notify_one();
                }
                status
            });
            app.work.blocking_lock().settings_open = false;
            if !shown.is_ok_and(|s| s.success()) {
                eprintln!("Could not open settings");
            }
            finished();
        });
    if result.is_err() {
        work.settings_open = false;
    }
}

#[cfg(windows)]
fn handle_requests(app: &crate::Shared, process: &mut std::process::Child) -> bool {
    use std::io::{BufRead, BufReader, Read};
    let Some(output) = process.stdout.take() else {
        return false;
    };
    let mut lines = BufReader::new(output).take(4096).lines();
    while let Some(Ok(line)) = lines.next() {
        let Some(version) = line.strip_prefix("UPDATE ") else {
            continue;
        };
        let result = crate::update::manual(app, version, || matches!(process.try_wait(), Ok(None)));
        if let Some(input) = WINDOW.lock().unwrap().as_mut() {
            let _ = input.write_all(&[result]);
        }
        if result == crate::update::STARTED {
            return true;
        }
    }
    false
}

pub use ui::show;
#[cfg(not(windows))]
pub fn icon() -> eframe::egui::IconData {
    ui::logo()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_must_be_absolute_and_writable_and_can_be_reset() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Vidéos et audio");
        let path = target.to_str().unwrap();
        assert!(validate_folder("relative").is_err());
        assert!(validate_folder(path).is_err());
        std::fs::create_dir(&target).unwrap();
        validate_folder(path).unwrap();
        assert_eq!(folder_path(path).unwrap(), target);
        assert_eq!(target.read_dir().unwrap().count(), 0);
        let file = tempfile::NamedTempFile::new_in(&target).unwrap();
        assert!(validate_folder(file.path().to_str().unwrap()).is_err());
        assert_eq!(folder_path("").ok(), crate::default_download_dir());
    }
    #[test]
    fn regional_variants_follow_supported_languages() {
        for (locale, index) in [
            ("pt_BR.UTF-8", 4),
            ("EN-GB", 1),
            ("fr-CA", 2),
            ("id_ID", 7),
            ("de", 6),
        ] {
            assert_eq!(locale_index(locale), Some(index));
        }
        assert_eq!(locale_index(""), None);
        assert_eq!(locale_index("xx"), None);
    }
    #[test]
    fn beta_builds_reject_automatic_installation() {
        if env!("CARGO_PKG_VERSION_PRE").is_empty() {
            return;
        }
        let data = Preferences {
            language: 0,
            login: false,
            mcp: false,
            folder: String::new(),
            updates: Updates {
                automatic: true,
                beta: true,
                hours: 24,
            },
        };
        assert!(data.save(true).is_err());
    }
    #[test]
    fn settings_guard_prevents_exit_and_update() {
        let mut work = crate::Work::default();
        assert!(work.can_update());
        #[cfg(windows)]
        {
            use std::time::{Duration, Instant};
            work.last_page = Some(Instant::now());
            assert!(!work.can_update());
            work.last_page = Some(Instant::now() - Duration::from_secs(61));
            assert!(work.can_update());
        }
        work.settings_open = true;
        assert!(!work.can_exit());
        assert!(!work.can_update());
        assert!(work.idle_for_update());
        let stream = work.streams.clone();
        assert!(!work.idle_for_update());
        drop(stream);
        work.status = crate::JobStatus::Downloading;
        assert!(!work.idle_for_update());
        work.status = crate::JobStatus::Idle;
        work.stopping = true;
        assert!(!work.idle_for_update());
    }
    #[test]
    fn settings_follow_the_system_display_language() {
        assert!((1..LANGS.len()).contains(&system_language()));
        assert_eq!(label(0, "name"), label(system_language(), "name"));
    }

    #[cfg(target_env = "msvc")]
    #[test]
    fn native_ui_uses_per_monitor_scaling() {
        use windows_sys::Win32::UI::HiDpi::*;
        unsafe {
            assert_ne!(
                AreDpiAwarenessContextsEqual(
                    GetThreadDpiAwarenessContext(),
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                ),
                0
            );
        }
    }

    #[test]
    fn tray_and_dialog_have_translations() {
        assert_eq!(label(2, "settings"), "Paramètres");
        assert_eq!(label(6, "save"), "Speichern");
        let translations: serde_json::Value =
            serde_json::from_str(include_str!("../packaging/languages.json")).unwrap();
        for (index, &lang) in LANGS.iter().enumerate().skip(1) {
            for key in translations["en"].as_object().unwrap().keys() {
                let text = translations[lang][key].as_str().unwrap_or_default();
                assert!(!text.trim().is_empty(), "Missing {lang}.{key}");
                assert_eq!(label(index, key), text);
            }
        }
    }
}
