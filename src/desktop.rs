use crate::{Shared, settings};
use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const EVENT: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2;
const EXIT: u32 = WM_APP + 3;
const REFRESH: u32 = WM_APP + 4;
const CALLBACK: u32 = WM_APP + 5;
static TASKBAR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const CLASS: &str = "olzi.MediaHelper.Notification";
const SETTINGS: u32 = 1;
const TOOLBOX: u32 = 2;
const QUIT: u32 = 3;

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub struct Tray(usize);

impl Tray {
    pub fn close(self) {
        unsafe {
            PostMessageW(self.0 as HWND, EXIT, 0, 0);
        }
    }
}

pub fn open_existing() {
    unsafe {
        let hwnd = FindWindowW(wide(CLASS).as_ptr(), null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, SHOW, 0, 0);
        }
    }
}

pub fn start(app: Shared, url: String) -> io::Result<Tray> {
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new().name("tray".into()).spawn(move || {
        // The window, icon and all Win32 messages are owned by this thread.
        unsafe {
            let name = wide(CLASS);
            let class = WNDCLASSW { hInstance: GetModuleHandleW(null()), lpszClassName: name.as_ptr(),
                lpfnWndProc: Some(procedure), ..Default::default() };
            if RegisterClassW(&class) == 0 {return;}
            let hwnd = CreateWindowExW(0,name.as_ptr(),null(),0,0,0,0,0,null_mut(),null_mut(),class.hInstance,null());
            if hwnd.is_null() {return;}
            let mut tray = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd:hwnd, uID:1,
                uFlags:NIF_MESSAGE|NIF_TIP|NIF_ICON, uCallbackMessage:CALLBACK,
                hIcon: LoadImageW(class.hInstance, 1usize as _, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR), ..Default::default()
            };
            let tip = wide(concat!("olzi Media Helper · ",env!("CARGO_PKG_VERSION")));
            tray.szTip[..tip.len()].copy_from_slice(&tip);
            if tray.hIcon.is_null() || Shell_NotifyIconW(NIM_ADD, &tray) == 0 {
                if !tray.hIcon.is_null() { DestroyIcon(tray.hIcon); }
                DestroyWindow(hwnd);
                return;
            }
            let restart = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            TASKBAR.store(restart, std::sync::atomic::Ordering::Relaxed);
            let _ = send.send(Tray(hwnd as usize));
            let preview = app.local_desktop;
            let mut msg = MSG::default();
            while GetMessageW(&mut msg,null_mut(),0,0)>0 {
                if msg.message == EXIT {break;}
                if msg.message == REFRESH { Shell_NotifyIconW(NIM_ADD,&tray); continue; }
                let action = match msg.message {
                    SHOW => TOOLBOX,
                    EVENT if matches!(msg.lParam as u32, WM_LBUTTONUP | WM_LBUTTONDBLCLK) => SETTINGS,
                    EVENT if msg.lParam as u32 == WM_RBUTTONUP => menu(hwnd,settings::language(preview)),
                    _ => {TranslateMessage(&msg);DispatchMessageW(&msg);continue;}
                };
                match action {
                    SETTINGS => settings::open(&app, || {}),
                    TOOLBOX => {let _ = crate::open_browser(&url);}
                    QUIT => {
                        let mut work = app.work.blocking_lock();
                        if work.settings_open {
                            drop(work);
                            settings::focus();
                            continue;
                        }
                        if !work.can_exit() {
                            drop(work);
                            let text = settings::label(settings::language(preview), "busy");
                            MessageBoxW(hwnd,wide(text).as_ptr(),wide("olzi Media Helper").as_ptr(),MB_OK|MB_ICONINFORMATION);
                        } else {
                            work.stopping = true;
                            app.stop.notify_one();
                        }
                    }
                    _ => ()
                }
            }
            Shell_NotifyIconW(NIM_DELETE, &tray);
            DestroyIcon(tray.hIcon);
            DestroyWindow(hwnd);
        }
    })?;
    receive
        .recv()
        .map_err(|_| io::Error::other("Could not create notification icon"))
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Shell notifications may be sent synchronously. Defer them to the owning message loop.
    unsafe {
        if msg == CALLBACK {
            PostMessageW(hwnd, EVENT, wp, lp);
            return 0;
        }
        if msg != 0 && msg == TASKBAR.load(std::sync::atomic::Ordering::Relaxed) {
            PostMessageW(hwnd, REFRESH, 0, 0);
            return 0;
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

unsafe fn build_menu(language: usize) -> HMENU {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() { return menu; }
        let labels = ["settings", "open", "quit"].map(|key| settings::label(language, key));
        for (index, label) in labels.iter().enumerate() {
            if index == 2 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, index + 1, wide(label).as_ptr());
        }
        menu
    }
}

unsafe fn menu(hwnd: HWND, language: usize) -> u32 {
    unsafe {
        let mut pt = windows_sys::Win32::Foundation::POINT::default();
        if GetCursorPos(&mut pt) == 0 { return 0; }
        // Track the taskbar monitor even when its scale differs from the primary display.
        SetWindowPos(hwnd, null_mut(), pt.x, pt.y, 1, 1, SWP_NOZORDER | SWP_NOACTIVATE);
        let menu = build_menu(language);
        if menu.is_null() { return 0; }
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        id as u32
    }
}

#[cfg(test)]
#[test]
fn tray_menu_has_localized_commands() {
    unsafe {
        let menu = build_menu(2);
        assert!(!menu.is_null());
        assert_eq!(GetMenuItemCount(menu), 4);
        for (index, id, key) in [(0, SETTINGS, "settings"), (1, TOOLBOX, "open"), (3, QUIT, "quit")] {
            assert_eq!(GetMenuItemID(menu, index), id);
            let mut buf = [0u16; 128];
            let len = GetMenuStringW(menu, id, buf.as_mut_ptr(), buf.len() as i32, MF_BYCOMMAND);
            assert_eq!(String::from_utf16_lossy(&buf[..len as usize]), settings::label(2, key));
        }
        DestroyMenu(menu);
    }
}
