use super::{HOURS, LANGS, Updates};
use std::io;
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn path(preview: bool) -> &'static str {
    if preview {
        r"Software\olzi\MediaHelperPreview"
    } else {
        r"Software\olzi\MediaHelper"
    }
}

fn name(preview: bool) -> &'static str {
    if preview {
        "olzi Media Helper Preview"
    } else {
        "olzi Media Helper"
    }
}

fn current_user() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

pub fn language(preview: bool) -> usize {
    current_user()
        .open_subkey(path(preview))
        .and_then(|k| k.get_value::<String, _>("Language"))
        .ok()
        .and_then(|code| LANGS.iter().position(|&s| s == code))
        .unwrap_or(0)
}

pub fn mcp_enabled(preview: bool) -> bool {
    current_user()
        .open_subkey(path(preview))
        .and_then(|k| k.get_value::<u32, _>("McpEnabled"))
        .is_ok_and(|value| value == 1)
}

pub fn updates(preview: bool) -> Updates {
    let key = current_user().open_subkey(path(preview)).ok();
    let read = |key_name: &str| key.as_ref()?.get_value::<u32, _>(key_name).ok();
    Updates {
        automatic: read("AutoUpdate") == Some(1),
        beta: read("BetaUpdates").map_or(preview, |value| value == 1),
        hours: read("CheckHours")
            .filter(|h| HOURS.contains(h))
            .unwrap_or(24),
    }
}

fn login_command(preview: bool) -> io::Result<String> {
    let exe = std::env::current_exe()?;
    let flag = if preview {
        "--background-preview"
    } else {
        "--background"
    };
    Ok(format!(
        "\"{}\" {flag}",
        exe.to_str()
            .ok_or_else(|| io::Error::other("Unsupported path"))?
    ))
}

pub(super) fn login_enabled(preview: bool) -> bool {
    let Ok(command) = login_command(preview) else {
        return false;
    };
    current_user()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(name(preview)))
        .is_ok_and(|v| v == command)
}

pub(super) fn folder(preview: bool) -> io::Result<String> {
    match current_user()
        .open_subkey(path(preview))
        .and_then(|k| k.get_value("DownloadFolder"))
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

pub(super) fn pick_folder(initial: &str) -> io::Result<Option<String>> {
    use windows::Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::GetActiveWindow, Shell::*},
    };
    use windows::core::HSTRING;
    fn choose(initial: &str) -> windows::core::Result<Option<String>> {
        // All COM objects are released before the apartment is uninitialized.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT,
            )?;
            if let Ok(path) = super::folder_path(initial)
                && let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                    &HSTRING::from(path.as_os_str()),
                    None,
                )
            {
                let _ = dialog.SetFolder(&item);
            }
            if let Err(e) = dialog.Show(Some(GetActiveWindow())) {
                if e.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(e);
            }
            let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let result = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            Ok(Some(result?))
        }
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(io::Error::other)?;
        let result = choose(initial);
        CoUninitialize();
        result.map_err(io::Error::other)
    }
}

pub(super) fn save(preview: bool, prefs: &super::Preferences) -> io::Result<()> {
    let (lang, login, policy, mcp) = (prefs.language, prefs.login, prefs.updates, prefs.mcp);
    let (key, _) = current_user().create_subkey(path(preview))?;
    key.set_value("Language", &LANGS[lang])?;
    if login != login_enabled(preview) {
        let (run, _) = current_user().create_subkey(RUN)?;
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
    key.set_value("DownloadFolder", &prefs.folder)?;
    key.set_value("McpEnabled", &u32::from(mcp))?;
    Ok(())
}

fn now() -> Option<u64> {
    Some(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs(),
    )
}

fn last_check(policy: Updates) -> &'static str {
    if policy.beta {
        "LastCheckWithBeta"
    } else {
        "LastCheck"
    }
}

fn elapsed(last: u64, now: u64, hours: u32) -> bool {
    last == 0 || now < last || now - last >= u64::from(hours) * 3600
}

pub fn due(preview: bool, policy: Updates) -> bool {
    let last = current_user()
        .open_subkey(path(preview))
        .and_then(|k| k.get_value::<u64, _>(last_check(policy)))
        .unwrap_or_default();
    now().is_some_and(|t| elapsed(last, t, policy.hours))
}

pub fn record_check(preview: bool, policy: Updates) -> bool {
    let Some(time) = now() else { return false };
    current_user()
        .create_subkey(path(preview))
        .and_then(|(key, _)| key.set_value(last_check(policy), &time))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interval_survives_restarts_and_clock_adjustments() {
        for hours in HOURS {
            let when = 1000 + u64::from(hours) * 3600;
            assert!(!elapsed(1000, when - 1, hours));
            assert!(elapsed(1000, when, hours));
            assert!(elapsed(1000, 900, hours));
        }
    }
}
