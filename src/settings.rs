#[path = "settings_ui.rs"]
mod ui;
use crate::desktop::wide;
use std::{io, ptr::{null, null_mut}, sync::{OnceLock, atomic::{AtomicPtr, Ordering}}};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Globalization::GetUserDefaultUILanguage,
    Graphics::{Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE}, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Accessibility::{HIGHCONTRASTW,HCF_HIGHCONTRASTON},Controls::*, Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const LANGS: [&str; 8] = ["", "en", "fr", "es", "pt", "it", "de", "id"];
const HOURS: [u32; 3] = [6, 24, 168];
static WINDOW: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(null_mut());
const REVEAL: u32 = WM_APP + 20;

pub fn focus() {
    let hwnd = WINDOW.load(Ordering::Acquire);
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, REVEAL, 0, 0); }
    }
}

// Create no settings thread or controls until requested. The tray keeps receiving messages.
pub fn open(app: &crate::Shared) {
    let mut work = app.work.blocking_lock();
    if work.stopping { return; }
    if work.settings_open {
        drop(work);
        focus();
        return;
    }
    work.settings_open = true;
    let app = app.clone();
    let thread = std::thread::Builder::new().name("settings".into()).spawn(move || {
        let _ = show(app.local_desktop);
        app.work.blocking_lock().settings_open = false;
    });
    if thread.is_err() { work.settings_open = false; }
}

const LANGUAGE: i32 = 104;
const STARTUP: i32 = 105;
const AUTO: i32 = 107;
const BETA: i32 = 109;
const FREQUENCY: i32 = 112;
const RELEASES: i32 = 113;

fn path(preview: bool) -> &'static str {
    if preview { r"Software\olzi\MediaHelperPreview" } else { r"Software\olzi\MediaHelper" }
}

fn name(preview: bool) -> &'static str {
    if preview { "olzi Media Helper Preview" } else { "olzi Media Helper" }
}

fn current_user() -> RegKey { RegKey::predef(HKEY_CURRENT_USER) }

pub fn language(preview: bool) -> usize {
    current_user().open_subkey(path(preview)).and_then(|k| k.get_value::<String,_>("Language"))
        .ok().and_then(|code| LANGS.iter().position(|&s| s == code)).unwrap_or(0)
}

fn system_language() -> usize {
    match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        12 => 2, 10 => 3, 22 => 4, 16 => 5, 7 => 6, 33 => 7, _ => 1,
    }
}

pub fn label(language: usize, key: &str) -> &'static str {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    let data = DATA.get_or_init(|| serde_json::from_str(include_str!("../packaging/languages.json")).unwrap_or_default());
    let code = match LANGS.get(language).copied().unwrap_or("") {
        "" => LANGS[system_language()],
        code => code
    };
    data[code][key].as_str().or_else(|| data["en"][key].as_str()).unwrap_or("olzi Media Helper")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Updates {
    pub automatic: bool,
    pub beta: bool,
    pub hours: u32,
}

pub fn updates(preview: bool) -> Updates {
    let key = current_user().open_subkey(path(preview)).ok();
    let read = |key_name: &str| key.as_ref()?.get_value::<u32,_>(key_name).ok();
    Updates {
        automatic: read("AutoUpdate") == Some(1),
        beta: read("BetaUpdates").map_or(preview, |value| value == 1),
        hours: read("CheckHours").filter(|h| HOURS.contains(h)).unwrap_or(24),
    }
}

fn login_command(preview: bool) -> io::Result<String> {
    let exe = std::env::current_exe()?;
    let flag = if preview { "--background-preview" } else { "--background" };
    Ok(format!("\"{}\" {flag}", exe.to_str().ok_or_else(|| io::Error::other("Unsupported path"))?))
}

fn login_enabled(preview: bool) -> bool {
    let Ok(command) = login_command(preview) else { return false };
    current_user().open_subkey(RUN).and_then(|k| k.get_value::<String,_>(name(preview)))
        .is_ok_and(|v| v == command)
}

fn save(preview: bool, lang: usize, login: bool, policy: Updates) -> io::Result<()> {
    let (key,_) = current_user().create_subkey(path(preview))?;
    key.set_value("Language", &LANGS[lang])?;
    if login != login_enabled(preview) {
        let (run,_) = current_user().create_subkey(RUN)?;
        if login {
            run.set_value(name(preview), &login_command(preview)?)?;
        } else {
            run.delete_value(name(preview))?;
        }
    }
    key.set_value("BetaUpdates", &u32::from(policy.beta))?;
    // Never opt into updates when a development build only saves display preferences.
    if crate::update::key(preview).is_some() {
        key.set_value("CheckHours", &policy.hours)?;
        key.set_value("AutoUpdate", &u32::from(policy.automatic))?;
    }
    Ok(())
}

fn dark_mode() -> bool {
    if ui::high_contrast() { return false; }
    current_user().open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32,_>("AppsUseLightTheme")).is_ok_and(|value| value == 0)
}

#[derive(Clone, Copy)]
struct Dialog {
    preview: bool,
    signed: bool,
    dark: bool,
    language: usize,
}

impl Dialog {
    unsafe fn theme(&self, hwnd: HWND) {
        let dark = i32::from(self.dark);
        unsafe {
            DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
            let mode = wide("DarkMode_Explorer");
            for id in [STARTUP, AUTO, BETA, LANGUAGE, FREQUENCY, RELEASES, IDOK, IDCANCEL] {
                SetWindowTheme(GetDlgItem(hwnd,id), if self.dark {mode.as_ptr()} else {null()}, null());
            }
            InvalidateRect(hwnd,null(),1);
        }
    }

    unsafe fn controls(&self, hwnd: HWND) {
        unsafe {
            let enabled = self.signed && IsDlgButtonChecked(hwnd,AUTO) == BST_CHECKED;
            EnableWindow(GetDlgItem(hwnd,AUTO), self.signed.into());
            EnableWindow(GetDlgItem(hwnd,FREQUENCY), enabled.into());
        }
    }

    unsafe fn translate(&self, hwnd: HWND, frequency: usize) {
        let tr = |key| label(self.language,key);
        unsafe {
            SetWindowTextW(hwnd,wide(&format!("olzi Media Helper · {}",tr("settings"))).as_ptr());
            for (id,key) in [(103,"language"),(STARTUP,"login"),(106,"loginHint"),
                (AUTO,"update"),(108,if self.signed {"updateHint"} else {"unavailable"}),
                (BETA,"beta"),(110,"betaHint"),(111,"frequency"),(IDOK,"save"),(IDCANCEL,"cancel")] {
                SetDlgItemTextW(hwnd,id,wide(tr(key)).as_ptr());
            }
            let combo = |id,values: &[&str],index| {
                SendDlgItemMessageW(hwnd,id,CB_RESETCONTENT,0,0);
                for item in values {
                    SendDlgItemMessageW(hwnd,id,CB_ADDSTRING,0,wide(item).as_ptr() as isize);
                }
                SendDlgItemMessageW(hwnd,id,CB_SETCURSEL,index,0);
            };
            let mut names: [&str; LANGS.len()] = std::array::from_fn(|i| label(i,"name"));
            let system = format!("{} · {}", tr("system"), label(system_language(), "name"));
            names[0] = &system;
            combo(LANGUAGE,&names,self.language);
            combo(FREQUENCY,&[tr("six"),tr("daily"),tr("weekly")],frequency);
        }
    }
}

// Win32 can re-enter the procedure while a control is being updated.
// Copy small values out of the thread-local slot before calling Windows.
thread_local! {
    static STATE: std::cell::Cell<Option<Dialog>> = const { std::cell::Cell::new(None) };
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    unsafe {
        let Some(mut d) = STATE.get() else { return 0; };
        let index = |id| SendDlgItemMessageW(hwnd,id,CB_GETCURSEL,0,0) as usize;
        let checked = |id| IsDlgButtonChecked(hwnd,id) == BST_CHECKED;
        match msg {
            WM_INITDIALOG => {
                WINDOW.store(hwnd, Ordering::Release);
                let prefs = updates(d.preview);
                let icon = LoadIconW(GetModuleHandleW(null()),1usize as _);
                SendMessageW(hwnd,WM_SETICON,ICON_BIG as _,icon as isize);
                SendMessageW(hwnd,WM_SETICON,ICON_SMALL as _,icon as isize);
                SetDlgItemTextW(hwnd,102,wide(env!("CARGO_PKG_VERSION")).as_ptr());
                CheckDlgButton(hwnd,STARTUP,login_enabled(d.preview).into());
                CheckDlgButton(hwnd,AUTO,(d.signed && prefs.automatic).into());
                CheckDlgButton(hwnd,BETA,prefs.beta.into());
                d.translate(hwnd,HOURS.iter().position(|h| *h==prefs.hours).unwrap_or(1));
                d.controls(hwnd);
                d.dark = dark_mode();
                STATE.set(Some(d));
                d.theme(hwnd);
                ui::install(hwnd);
                // A background launch can supply SW_HIDE for the first ShowWindow.
                // Wait for DialogBox to finish its initial show before bringing it up.
                if lp != 0 {
                    PostMessageW(hwnd, REVEAL, 0, 0);
                    // PMv2 may consume the launcher's hidden show state after the first
                    // posted message. Check once after startup, without a polling loop.
                    SetTimer(hwnd, REVEAL as usize, 120, None);
                }
            }
            WM_TIMER if wp == REVEAL as usize => {
                KillTimer(hwnd, wp);
                if IsWindowVisible(hwnd) == 0 { PostMessageW(hwnd, REVEAL, 0, 0); }
            }
            REVEAL => {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                if IsWindowVisible(hwnd) == 0 {
                    SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
                }
                SetForegroundWindow(hwnd);
            }
            WM_SETTINGCHANGE => {
                d.dark = dark_mode();
                STATE.set(Some(d));
                d.theme(hwnd);
            }
            WM_DRAWITEM if matches!(wp as i32, LANGUAGE | FREQUENCY) && lp != 0 => {
                ui::item(d, &*(lp as *const DRAWITEMSTRUCT));
            }
            WM_DPICHANGED => {
                // Let the PMv2 dialog manager reflow the controls before resizing list rows.
                PostMessageW(hwnd, WM_APP + 21, 0, 0);
                return 0;
            }
            m if m == WM_APP + 21 => ui::size_lists(hwnd),
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN if !ui::high_contrast() => {
                let dc = wp as HDC;
                let p = ui::palette(d.dark);
                let muted = msg == WM_CTLCOLORSTATIC && matches!(GetDlgCtrlID(lp as HWND),102|106|108|110);
                SetTextColor(dc, if muted {p.muted} else {p.text});
                SetBkColor(dc,p.bg);
                SetDCBrushColor(dc,p.bg);
                return GetStockObject(DC_BRUSH) as isize;
            }
            WM_CLOSE => { EndDialog(hwnd,0); }
            WM_COMMAND => match (wp & 0xffff) as i32 {
                IDCANCEL => { EndDialog(hwnd,0); }
                AUTO => d.controls(hwnd),
                RELEASES => {
                    let url = if checked(BETA) {
                        "https://github.com/OlziYT/olzi-media-helper/releases"
                    } else {
                        "https://github.com/OlziYT/olzi-media-helper/releases/latest"
                    };
                    let _ = crate::open_browser(url);
                }
                LANGUAGE if (wp>>16) as u32 == CBN_SELCHANGE => {
                    let i = index(LANGUAGE);
                    if i < LANGS.len() {
                        d.language = i;
                        STATE.set(Some(d));
                        d.translate(hwnd,index(FREQUENCY));
                    }
                }
                IDOK => {
                    let policy = Updates {
                        automatic: checked(AUTO), beta: checked(BETA),
                        hours: HOURS.get(index(FREQUENCY)).copied().unwrap_or(24)
                    };
                    if save(d.preview, d.language, checked(STARTUP), policy).is_ok() {
                        EndDialog(hwnd,1);
                    } else {
                        MessageBoxW(hwnd,wide(label(d.language,"failed")).as_ptr(),wide(name(d.preview)).as_ptr(),MB_OK | MB_ICONERROR);
                    }
                }
                _ => return 0
            }
            _ => return 0
        }
        1
    }
}

pub fn show(preview: bool) -> io::Result<()> {
    let dialog = Dialog { preview, signed: crate::update::key(preview).is_some(), dark: false, language: language(preview) };
    STATE.set(Some(dialog));
    let result = unsafe {
        DialogBoxParamW(GetModuleHandleW(null()),101usize as _,null_mut(),Some(procedure),1)
    };
    WINDOW.store(null_mut(), Ordering::Release);
    STATE.set(None);
    if result == -1 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

fn now() -> Option<u64> {
    Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}

fn last_check(policy: Updates) -> &'static str {
    if policy.beta { "LastCheckWithBeta" } else { "LastCheck" }
}

fn elapsed(last:u64, now:u64, hours:u32) -> bool {
    last == 0 || now < last || now - last >= u64::from(hours) * 3600
}

pub fn due(preview: bool, policy: Updates) -> bool {
    let last = current_user().open_subkey(path(preview))
        .and_then(|k| k.get_value::<u64,_>(last_check(policy))).unwrap_or_default();
    now().is_some_and(|t| elapsed(last,t,policy.hours))
}

pub fn record_check(preview: bool, policy: Updates) -> bool {
    let Some(time) = now() else { return false };
    current_user().create_subkey(path(preview))
        .and_then(|(key,_)| key.set_value(last_check(policy), &time)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_can_be_revealed_after_a_hidden_launch() {
        STATE.set(Some(Dialog { preview: true, signed: false, dark: false, language: 2 }));
        unsafe {
            let hwnd = CreateDialogParamW(
                GetModuleHandleW(null()), 101usize as _, null_mut(), Some(procedure), 1,
            );
            assert!(!hwnd.is_null());
            ShowWindow(hwnd, SW_HIDE);
            assert_eq!(IsWindowVisible(hwnd), 0);
            let mut msg = MSG::default();
            assert_ne!(PeekMessageW(&mut msg, hwnd, REVEAL, REVEAL, PM_REMOVE), 0);
            DispatchMessageW(&msg);
            assert_ne!(IsWindowVisible(hwnd), 0);
            ShowWindow(hwnd, SW_HIDE);
            SendMessageW(hwnd, REVEAL, 0, 0);
            assert_ne!(IsWindowVisible(hwnd), 0);
            DestroyWindow(hwnd);
        }
        STATE.set(None);
        WINDOW.store(null_mut(), Ordering::Release);
    }

    #[test]
    fn native_dialog_handles_translation_and_update_controls() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        // Use the real dialog resource without showing a window, saving settings
        // or changing Windows startup. No installer or desktop session required.
        STATE.set(Some(Dialog { preview: true, signed: false, dark: false, language: 1 }));
        unsafe {
            let hwnd = CreateDialogParamW(
                GetModuleHandleW(null()), 101usize as _, null_mut(), Some(procedure), 0,
            );
            assert!(!hwnd.is_null(), "{}", io::Error::last_os_error());
            let text = |id| {
                let mut buf = [0u16; 512];
                let len = GetDlgItemTextW(hwnd, id, buf.as_mut_ptr(), buf.len() as i32);
                String::from_utf16_lossy(&buf[..len as usize])
            };
            let enabled = |id| IsWindowEnabled(GetDlgItem(hwnd, id)) != 0;
            assert_eq!(text(102), env!("CARGO_PKG_VERSION"));
            assert!(enabled(STARTUP) && enabled(BETA));
            assert!(!enabled(AUTO) && !enabled(FREQUENCY));
            assert_eq!(SendDlgItemMessageW(hwnd, LANGUAGE, CB_GETCOUNT, 0, 0), LANGS.len() as isize);
            assert_eq!(SendDlgItemMessageW(hwnd, FREQUENCY, CB_GETCOUNT, 0, 0), HOURS.len() as isize);
            SendDlgItemMessageW(hwnd, FREQUENCY, CB_SETCURSEL, 2, 0);
            for language in 1..LANGS.len() {
                SendDlgItemMessageW(hwnd, LANGUAGE, CB_SETCURSEL, language, 0);
                let event = LANGUAGE as usize | ((CBN_SELCHANGE as usize) << 16);
                SendMessageW(hwnd, WM_COMMAND, event, GetDlgItem(hwnd, LANGUAGE) as isize);
                for (id, name) in [(STARTUP, "login"), (AUTO, "update"), (108, "unavailable"),
                    (BETA, "beta"), (IDOK, "save"), (IDCANCEL, "cancel")] {
                    assert_eq!(text(id), label(language, name));
                }
                assert_eq!(SendDlgItemMessageW(hwnd, FREQUENCY, CB_GETCURSEL, 0, 0), 2);
            }
            let mut dialog = STATE.get().unwrap();
            dialog.signed = true;
            for checked in [true, false] {
                CheckDlgButton(hwnd, AUTO, checked.into());
                dialog.controls(hwnd);
                assert!(enabled(AUTO));
                assert_eq!(enabled(FREQUENCY), checked);
            }
            assert_ne!(DestroyWindow(hwnd), 0);
        }
        STATE.set(None);
        WINDOW.store(null_mut(), Ordering::Release);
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
    fn settings_follow_the_windows_display_language() {
        assert!((1..LANGS.len()).contains(&system_language()));
        assert_eq!(label(0, "name"), label(system_language(), "name"));
    }

    #[cfg(target_env = "msvc")]
    #[test]
    fn native_ui_uses_per_monitor_scaling() {
        use windows_sys::Win32::UI::HiDpi::*;
        unsafe {
            assert_ne!(AreDpiAwarenessContextsEqual(
                GetThreadDpiAwarenessContext(), DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            ), 0);
        }
    }

    #[test]
    fn resources_are_embedded() {
        use windows_sys::Win32::System::LibraryLoader::FindResourceW;
        unsafe {
            let module = GetModuleHandleW(null());
            assert!(!FindResourceW(module, 101usize as _, RT_DIALOG).is_null());
            assert!(!FindResourceW(module, 1usize as _, RT_GROUP_ICON).is_null());
        }
    }
    #[test]
    fn interval_survives_restarts_and_clock_adjustments() {
        for hours in HOURS {
            let when = 1000+u64::from(hours)*3600;
            assert!(!elapsed(1000,when-1,hours));
            assert!(elapsed(1000,when,hours));
            assert!(elapsed(1000,900,hours));
        }
    }
    #[test]
    fn tray_and_dialog_have_translations() {
        assert_eq!(label(2,"settings"), "Paramètres");
        assert_eq!(label(6,"save"), "Speichern");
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
