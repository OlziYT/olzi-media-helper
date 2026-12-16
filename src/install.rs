//! Windows setup runs the bundled copy from its temporary directory. Reuse
//! the installed companion's authenticated, cooperative quit (including v1).
use crate::{DEV_ORIGIN, HOST, SITE_ORIGIN, activity::Activity};
use std::net::SocketAddrV4;
use std::os::windows::{
    ffi::OsStringExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::{
    Foundation::ERROR_INSUFFICIENT_BUFFER,
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_LISTENER,
    },
    Networking::WinSock::AF_INET,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
};

// Exit codes consumed by packaging/windows.nsi. Any unknown result requires
// manual intervention, never a forced process termination.
const CLOSING: i32 = 0;
const ACTIVE: i32 = 10;
const IN_USE: i32 = 11;
const MCP_ACTIVE: i32 = 12;
const KEEP_LEGACY: i32 = 13;

pub fn replacing() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.with_file_name(".olzi-setup.lock")
            .try_exists()
            .unwrap_or(true)
    })
}

fn listener_pid(address: SocketAddrV4) -> Option<u32> {
    // MIB_TCPTABLE_OWNER_PID has a variable-length array of DWORD-aligned rows.
    let mut buffer = vec![0u32; 1024];
    for _ in 0..3 {
        let mut size = (buffer.len() * size_of::<u32>()) as u32;
        let result = unsafe {
            GetExtendedTcpTable(
                buffer.as_mut_ptr().cast(),
                &mut size,
                0,
                AF_INET.into(),
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if result == ERROR_INSUFFICIENT_BUFFER && size <= 4 * 1024 * 1024 {
            buffer.resize((size as usize).div_ceil(size_of::<u32>()), 0);
            continue;
        }
        if result != 0 {
            return None;
        }
        // The API returns the IPv4 address and port in network byte order.
        let count = buffer[0] as usize;
        const OFFSET: usize = std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table);
        let bytes = (size as usize).min(size_of_val(buffer.as_slice()));
        if count > bytes.checked_sub(OFFSET)? / size_of::<MIB_TCPROW_OWNER_PID>() {
            return None;
        }
        // The entire row array fits in the initialized, DWORD-aligned buffer.
        let rows = unsafe {
            std::slice::from_raw_parts(
                buffer
                    .as_ptr()
                    .byte_add(OFFSET)
                    .cast::<MIB_TCPROW_OWNER_PID>(),
                count,
            )
        };
        let row = rows.iter().find(|row| {
            row.dwLocalAddr.to_ne_bytes() == address.ip().octets()
                && u16::from_be(row.dwLocalPort as u16) == address.port()
        })?;
        return Some(row.dwOwningPid);
    }
    None
}

fn process_path(pid: u32) -> Option<PathBuf> {
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    if unsafe { QueryFullProcessImageNameW(handle.as_raw_handle(), 0, path.as_mut_ptr(), &mut len) }
        == 0
    {
        return None;
    }
    Some(std::ffi::OsString::from_wide(&path[..len as usize]).into())
}

fn active(state: &str) -> Option<bool> {
    match state {
        "analyzing" | "downloading" | "processing" | "ready" => Some(true),
        "idle" | "done" | "failed" | "cancelled" => Some(false),
        _ => None,
    }
}

fn request_close(target: &Path, preview: bool) -> Option<i32> {
    let address = HOST.parse().ok()?;
    let activity = Activity::for_exe(target).ok()?;
    let pid = listener_pid(address);
    let tray = match pid {
        Some(pid) => process_path(pid)?.canonicalize().ok()? == target.canonicalize().ok()?,
        None => false,
    };
    if !tray {
        if activity.connected().ok()? {
            return Some(if activity.drain().is_ok() {
                CLOSING
            } else {
                MCP_ACTIVE
            });
        }
        // Early local MCP previews have no work lock or shutdown command.
        // Their engines and process must stay intact until the client exits.
        if preview
            && pid.is_none()
            && crate::settings::mcp_enabled(true)
            && target.file_name()? == "olzi-media-helper.exe"
            && target.parent()?.join("version.txt").is_file()
            && crate::engine_setup::same_engines(target.parent()?)
        {
            return Some(KEEP_LEGACY);
        }
        return None;
    }
    let origin = if preview { DEV_ORIGIN } else { SITE_ORIGIN };
    let agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .new_agent();
    let mut challenge = [0; 32];
    getrandom::fill(&mut challenge).ok()?;
    let base = format!("http://{HOST}/v1");
    let mut connected = agent
        .post(format!("{base}/connect"))
        .header("Origin", origin)
        .header("Content-Type", "application/json")
        .send(serde_json::json!({"challenge": hex::encode(challenge)}).to_string())
        .ok()?;
    if connected.status() != 200 {
        return None;
    }
    let body = connected
        .body_mut()
        .with_config()
        .limit(512)
        .read_to_vec()
        .ok()?;
    let data: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let token = data["token"].as_str()?;
    if token.len() != 64 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let auth = format!("Bearer {token}");
    let mut status = agent
        .get(format!("{base}/status"))
        .header("Origin", origin)
        .header("Authorization", &auth)
        .call()
        .ok()?;
    if status.status() != 200 {
        return None;
    }
    let body = status
        .body_mut()
        .with_config()
        .limit(8192)
        .read_to_vec()
        .ok()?;
    let data: serde_json::Value = serde_json::from_slice(&body).ok()?;
    if active(data["state"].as_str()?)? {
        return Some(ACTIVE);
    }
    let Ok(_sessions) = activity.drain() else {
        return Some(MCP_ACTIVE);
    };
    if listener_pid(address) != pid {
        return None;
    }
    // The server checks its work lock again before setting stopping.
    let response = agent
        .post(format!("{base}/quit"))
        .header("Origin", origin)
        .header("Authorization", auth)
        .header("X-Olzi-Install", "1")
        .send_empty()
        .ok()?;
    (response.status() == 204).then_some(CLOSING)
}

pub fn prepare(target: &Path, preview: bool) -> i32 {
    request_close(target, preview).unwrap_or(IN_USE)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_inactive_states_allow_installation() {
        for state in ["downloading", "analyzing", "processing", "ready"] {
            assert_eq!(active(state), Some(true));
        }
        for state in ["idle", "done", "cancelled", "failed"] {
            assert_eq!(active(state), Some(false));
        }
        assert_eq!(active("unknown"), None);
    }
    #[test]
    fn identifies_the_executable_owning_a_local_listener() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let std::net::SocketAddr::V4(address) = server.local_addr().unwrap() else {
            unreachable!()
        };
        let pid = listener_pid(address).unwrap();
        assert_eq!(pid, std::process::id());
        assert_eq!(
            process_path(pid).unwrap().canonicalize().unwrap(),
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
    }

    #[tokio::test]
    async fn quit_rechecks_for_work_and_pending_files_after_the_initial_probe() {
        use crate::{App, JobStatus, Work, media, quit};
        use axum::{
            extract::State,
            http::{HeaderMap, HeaderValue, StatusCode},
        };
        use std::sync::Arc;
        use tokio::sync::{Mutex, Notify};

        let dir = tempfile::tempdir().unwrap();
        for name in ["ffmpeg.exe", "ffprobe.exe", "deno.exe", "yt-dlp.exe"] {
            std::fs::File::create(dir.path().join(name)).unwrap();
        }
        let app = Arc::new(App {
            origin: HeaderValue::from_static(DEV_ORIGIN),
            local_desktop: true,
            resident: true,
            secret: [0; 32],
            pairing: Mutex::new(None),
            engines: media::Engines::new(
                dir.path().into(),
                media::Destination::Fixed(dir.path().into()),
            )
            .unwrap(),
            work: Mutex::new(Work::default()),
            stop: Notify::new(),
        });
        let request = || {
            let mut headers = HeaderMap::new();
            headers.insert("x-olzi-install", HeaderValue::from_static("1"));
            quit(State(app.clone()), headers)
        };
        assert!(app.work.lock().await.can_exit());
        app.work.lock().await.status = JobStatus::Downloading;
        assert_eq!(request().await, StatusCode::CONFLICT);
        {
            let mut work = app.work.lock().await;
            work.status = JobStatus::Ready {
                name: "test.mp3".into(),
                file_id: "fixture".into(),
            };
            work.file = Some(Arc::new(media::ReadyFile {
                path: tempfile::NamedTempFile::new_in(&dir)
                    .unwrap()
                    .into_temp_path(),
                name: "test.mp3".into(),
                created: std::time::Instant::now(),
            }));
        }
        assert_eq!(request().await, StatusCode::CONFLICT);
        assert!(!app.work.lock().await.stopping);
        // The user can still explicitly quit after saving the file.
        assert_eq!(
            quit(State(app.clone()), HeaderMap::new()).await,
            StatusCode::NO_CONTENT
        );
        assert!(app.work.lock().await.stopping);
    }
}
