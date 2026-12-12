use crate::Shared;
use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Globalization::GetUserDefaultUILanguage,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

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

pub fn updates_enabled(preview: bool) -> bool {
    let path = if preview {
        r"Software\olzi\MediaHelperPreview"
    } else {
        r"Software\olzi\MediaHelper"
    };
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(path)
        .and_then(|key| key.get_value::<u32, _>("AutoUpdate"))
        .unwrap_or(0)
        == 1
}

fn wide(text: &str) -> Vec<u16> {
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
                hIcon: icon(), ..Default::default()
            };
            let tip = wide(concat!("olzi Media Helper · ",env!("CARGO_PKG_VERSION")));
            tray.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(NIM_ADD, &tray);
            let restart = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            TASKBAR.store(restart, std::sync::atomic::Ordering::Relaxed);
            let _ = send.send(Tray(hwnd as usize));
            let fr = GetUserDefaultUILanguage() & 0x3ff == 12;
            let mut msg = MSG::default();
            while GetMessageW(&mut msg,null_mut(),0,0)>0 {
                if msg.message == EXIT {break;}
                if msg.message == REFRESH { Shell_NotifyIconW(NIM_ADD,&tray); continue; }
                let action = match msg.message {
                    SHOW => TOOLBOX,
                    EVENT if msg.lParam as u32 == WM_LBUTTONUP => SETTINGS,
                    EVENT if msg.lParam as u32 == WM_RBUTTONUP => menu(hwnd,fr),
                    _ => {TranslateMessage(&msg);DispatchMessageW(&msg);continue;}
                };
                match action {
                    SETTINGS => {
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe.with_file_name("olzi-media-settings.exe")).spawn();
                        }
                    }
                    TOOLBOX => {let _ = crate::open_browser(&url);}
                    QUIT => {
                        let mut work = app.work.blocking_lock();
                        if !work.can_exit() {
                            drop(work);
                            let text = if fr {"Une opération est en cours. Réessayez une fois le traitement terminé."} else {"Please wait for the current task to finish."};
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

unsafe fn menu(hwnd: HWND, fr: bool) -> u32 {
    unsafe {
        let menu = CreatePopupMenu();
        let labels = if fr {
            ["Paramètres…", "Ouvrir la toolbox", "Quitter"]
        } else {
            ["Settings…", "Open toolbox", "Quit"]
        };
        for (index, label) in labels.iter().enumerate() {
            if index == 2 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, index + 1, wide(label).as_ptr());
        }
        let mut pt = windows_sys::Win32::Foundation::POINT::default();
        GetCursorPos(&mut pt);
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

// 16 px indigo tile with a white download arrow, BGRA bottom-up.
unsafe fn icon() -> HICON {
    let mut pixels = [0u8; 16 * 16 * 4];
    let mut mask = [0u8; 32];
    for y in 0..16usize {
        for x in 0..16usize {
            if x.min(15 - x) + y.min(15 - y) < 2 {
                mask[y * 2 + x / 8] |= 128 >> (x % 8);
                continue;
            }
            let arrow = (x == 7 || x == 8) && (3..=10).contains(&y)
                || (6..=10).contains(&y) && (x.abs_diff(7).min(x.abs_diff(8)) + y == 10)
                || y == 12 && (3..=12).contains(&x);
            let at = ((15 - y) * 16 + x) * 4;
            pixels[at..at + 4].copy_from_slice(if arrow {
                &[255; 4]
            } else {
                &[212, 78, 88, 255]
            });
        }
    }
    unsafe {
        CreateIcon(
            GetModuleHandleW(null()),
            16,
            16,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr(),
        )
    }
}
