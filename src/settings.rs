#[cfg(windows)]
#[path = "settings_windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "settings_unix.rs"]
mod platform;
#[path = "settings_ui.rs"]
mod ui;

pub use platform::language;
#[cfg(windows)]
pub use platform::{due, record_check, updates};
use std::{
    io::{self, Write},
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Preferences {
    language: usize,
    login: bool,
    updates: Updates,
}
impl Preferences {
    fn load(preview: bool) -> Self {
        Self {
            language: language(preview),
            login: platform::login_enabled(preview),
            updates: platform::updates(preview),
        }
    }
    fn save(self, preview: bool) -> io::Result<()> {
        if self.language >= LANGS.len()
            || !HOURS.contains(&self.updates.hours)
            || (self.updates.automatic && !signed(preview))
        {
            return Err(io::Error::other("Unsupported preferences"));
        }
        platform::save(preview, self.language, self.login, self.updates)
    }
}

// OpenGL, fonts and the window event loop live only in the short-lived child.
// The pipe accepts a focus request only. No settings endpoint is exposed on HTTP.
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
                Command::new(exe)
                    .args([flag, "--from-tray"])
                    .stdin(Stdio::piped())
                    .spawn()
            });
            let shown = child.and_then(|mut process| {
                *WINDOW.lock().unwrap() = process.stdin.take();
                let status = process.wait();
                *WINDOW.lock().unwrap() = None;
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

pub use ui::show;
#[cfg(not(windows))]
pub fn icon() -> eframe::egui::IconData {
    ui::logo()
}

#[cfg(test)]
mod tests {
    use super::*;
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
        work.settings_open = true;
        assert!(!work.can_exit());
        assert!(!work.can_update());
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
