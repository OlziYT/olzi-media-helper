use crate::{Shared, releases::version, settings};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;

const LOCAL: &str = "http://127.0.0.1:3000/__media-preview/olzi-media-helper-local-win32-x64.exe";
const PUBLIC: &str = "https://tools.olzi.dev/updates/win32-x64.json";
const BETA: &str = "https://tools.olzi.dev/updates/win32-x64-beta.json";
const MAX_SIZE: u64 = 512 * 1024 * 1024;

pub fn key(preview: bool) -> Option<VerifyingKey> {
    // Test builds must never poll or install an update, even with inherited
    // build variables or preferences from an older local installation.
    if !env!("CARGO_PKG_VERSION_PRE").is_empty() {
        return None;
    }
    let source = if preview {
        option_env!("OLZI_PREVIEW_KEY")
    } else {
        Some(include_str!("../packaging/release-ed25519.pub").trim())
    }?;
    VerifyingKey::from_bytes(&hex::decode(source).ok()?.try_into().ok()?).ok()
}

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

#[derive(Deserialize)]
struct Release {
    channel: String,
    target: String,
    version: String,
    size: u64,
    sha256: String,
    url: String,
    expires: u64,
}

fn now() -> Option<u64> {
    Some(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs(),
    )
}

fn verify_at(
    data: &[u8],
    key: &VerifyingKey,
    preview: bool,
    beta: bool,
    now: u64,
) -> Option<Option<Release>> {
    let signed: Envelope = serde_json::from_slice(data).ok()?;
    let signature = Signature::from_slice(&hex::decode(signed.signature).ok()?).ok()?;
    key.verify_strict(signed.payload.as_bytes(), &signature)
        .ok()?;
    let item: Release = serde_json::from_str(&signed.payload).ok()?;
    if item.target != "win32-x64"
        || item.size == 0
        || item.size > MAX_SIZE
        || item.sha256.len() != 64
        || !item.sha256.bytes().all(|c| c.is_ascii_hexdigit())
        || item.expires <= now
        || item.expires > now.checked_add(31 * 86400)?
    {
        return None;
    }
    if item.version.contains('-') != beta {
        return None;
    }
    if preview {
        if beta || item.channel != "preview" || item.url != LOCAL {
            return None;
        }
    } else if item.channel != (if beta { "beta" } else { "release" })
        || item.url
            != format!(
                "https://github.com/OlziYT/olzi-media-helper/releases/download/v{0}/olzi-media-helper-{0}-win32-x64.exe",
                item.version
            )
    {
        return None;
    }
    Some((version(&item.version)? > version(env!("CARGO_PKG_VERSION"))?).then_some(item))
}

fn staging(preview: bool) -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("olzi")
            .join("MediaUpdates")
            .join(if preview { "preview" } else { "release" }),
    )
}

fn agent(preview: bool) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .https_only(!preview)
        .max_redirects(if preview { 0 } else { 4 })
        .timeout_global(Some(Duration::from_secs(300)));
    if preview { config.proxy(None) } else { config }
        .build()
        .new_agent()
}

fn available(preview: bool, beta: bool) -> Result<Option<Release>, ()> {
    let key = key(preview).ok_or(())?;
    let agent = agent(preview);
    let url = if preview {
        format!("{LOCAL}?manifest=1")
    } else {
        PUBLIC.to_owned()
    };
    let manifest = |url: &str, beta| {
        let mut response = agent
            .get(url)
            .config()
            .timeout_global(Some(Duration::from_secs(15)))
            .build()
            .call()
            .ok()?;
        if response.status() != 200 {
            return None;
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(8192)
            .read_to_vec()
            .ok()?;
        if beta
            && serde_json::from_slice::<serde_json::Value>(&bytes).ok()?
                == serde_json::json!({"available":false})
        {
            return Some(None);
        }
        verify_at(&bytes, &key, preview, beta, now()?)
    };
    let stable = manifest(&url, false);
    let beta = if beta && !preview {
        manifest(BETA, true)
    } else {
        Some(None)
    };
    let failed = stable.is_none() || beta.is_none();
    let latest = stable
        .flatten()
        .into_iter()
        .chain(beta.flatten())
        .max_by_key(|r| version(&r.version));
    if failed && latest.is_none() {
        return Err(());
    }
    Ok(latest)
}

pub fn check(preview: bool, beta: bool) -> Result<Option<String>, ()> {
    Ok(available(preview, beta)?.map(|item| item.version))
}

fn fetch(
    preview: bool,
    policy: settings::Updates,
    requested: Option<&str>,
    mut still_requested: impl FnMut() -> bool,
) -> Option<(tempfile::NamedTempFile, Release)> {
    let item = available(preview, policy.beta).ok()??;
    if requested.is_some_and(|expected| item.version != expected) {
        return None;
    }
    if !still_requested() || settings::updates(preview) != policy {
        return None;
    }
    let agent = agent(preview);
    let dir = staging(preview)?;
    std::fs::create_dir_all(&dir).ok()?;
    let mut out = tempfile::Builder::new()
        .prefix("olzi-update-")
        .suffix(".exe")
        .tempfile_in(dir)
        .ok()?;
    let mut response = agent.get(&item.url).call().ok()?;
    if response.status() != 200 {
        return None;
    }
    let mut reader = response.body_mut().as_reader().take(item.size + 1);
    let mut buffer = vec![0; 128 * 1024];
    let mut written = 0u64;
    let mut check_at = 0;
    loop {
        if written >= check_at {
            if !still_requested() || settings::updates(preview) != policy {
                return None;
            }
            check_at = written + 1024 * 1024;
        }
        let count = reader.read(&mut buffer).ok()?;
        if count == 0 {
            break;
        }
        out.write_all(&buffer[..count]).ok()?;
        written += count as u64;
    }
    (written == item.size).then_some((out, item))
}

fn validated(
    file: tempfile::NamedTempFile,
    item: Release,
) -> Option<(tempfile::TempPath, std::fs::File)> {
    let path = file.into_temp_path();
    // Keep the verified file open without write or delete sharing through process creation.
    let mut locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .ok()?;
    let (size, digest) = crate::sha256(&mut locked).ok()?;
    if size != item.size || digest != item.sha256 {
        return None;
    }
    Some((path, locked))
}

fn clean_installers(preview: bool) {
    let Some(dir) = staging(preview) else {
        return;
    };
    let Ok(items) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in items.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with("olzi-update-")
            && name.ends_with(".exe")
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn drain_mcp() -> io::Result<crate::activity::Activity> {
    crate::activity::Activity::here()?.drain()
}

fn start(path: tempfile::TempPath, lock: std::fs::File) -> bool {
    let started = std::process::Command::new(&path)
        .args(["/S", "/UPDATE"])
        .spawn();
    drop(lock);
    if started.is_err() {
        return false;
    }
    let _ = path.keep();
    true
}

pub const BUSY: u8 = b'B';
pub const MCP_OPEN: u8 = b'M';
pub const FAILED: u8 = b'E';
pub const STARTED: u8 = b'S';

// Only the settings child may request a version. The parent chooses the
// endpoint itself, rechecks the signature and pins the exact version shown.
pub fn manual(app: &Shared, requested: &str, mut open: impl FnMut() -> bool) -> u8 {
    let preview = app.local_desktop;
    if version(requested).is_none() || key(preview).is_none() {
        return FAILED;
    }
    let idle = |work: &crate::Work| work.settings_open && work.idle_for_update();
    if !idle(&app.work.blocking_lock()) {
        return BUSY;
    }
    let policy = settings::updates(preview);
    let Some((file, item)) = fetch(preview, policy, Some(requested), &mut open) else {
        return FAILED;
    };
    let expires = item.expires;
    let Some((path, lock)) = validated(file, item) else {
        return FAILED;
    };
    if !open() || settings::updates(preview) != policy || !now().is_some_and(|t| t < expires) {
        return FAILED;
    }
    if !idle(&app.work.blocking_lock()) {
        return BUSY;
    }
    let Ok(_sessions) = drain_mcp() else {
        return MCP_OPEN;
    };
    let mut work = app.work.blocking_lock();
    if !idle(&work) {
        return BUSY;
    }
    if !open() || settings::updates(preview) != policy || !now().is_some_and(|t| t < expires) {
        return FAILED;
    }
    if !start(path, lock) {
        return FAILED;
    }
    work.stopping = true;
    STARTED
}

pub async fn monitor(app: Shared) {
    let preview = app.local_desktop;
    if key(preview).is_none() {
        return;
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    if !app.work.lock().await.settings_open {
        clean_installers(preview);
    }
    loop {
        tokio::time::sleep(Duration::from_secs(30)).await;
        let policy = settings::updates(preview);
        if !policy.automatic
            || !settings::due(preview, policy)
            || !app.work.lock().await.can_update()
        {
            continue;
        }
        if !settings::record_check(preview, policy) {
            continue;
        }
        let Ok(Some((file, item))) =
            tokio::task::spawn_blocking(move || fetch(preview, policy, None, || true)).await
        else {
            continue;
        };
        let expires = item.expires;
        let Ok(Some((path, lock))) =
            tokio::task::spawn_blocking(move || validated(file, item)).await
        else {
            continue;
        };
        loop {
            let work = app.work.lock().await;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            if work.stopping
                || settings::updates(preview) != policy
                || !now.is_ok_and(|t| t.as_secs() < expires)
            {
                break;
            }
            let ready = work.can_update();
            drop(work);
            // A real MCP job can outlast the check interval. Keep the verified
            // download and try again after the call completes.
            if ready && let Ok(Ok(_sessions)) = tokio::task::spawn_blocking(drain_mcp).await {
                let mut work = app.work.lock().await;
                if !work.can_update()
                    || settings::updates(preview) != policy
                    || !self::now().is_some_and(|t| t < expires)
                {
                    continue;
                }
                if start(path, lock) {
                    work.stopping = true;
                    app.stop.notify_one();
                    return;
                }
                break;
            }
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn prerelease_builds_disable_both_update_keys() {
        if !env!("CARGO_PKG_VERSION_PRE").is_empty() {
            assert!(key(false).is_none());
            assert!(key(true).is_none());
        }
    }

    #[test]
    fn beta_channel_requires_a_signed_matching_release() {
        assert!(version("1.0.0") > version("1.0.0-beta.12"));
        assert!(version("1.0.0-beta.12") > version("1.0.0-beta.2"));
        assert!(version("1.0.0-beta.0").is_none());
        assert!(version("1.0.0-beta.01").is_none());
        let signer = SigningKey::from_bytes(&[5; 32]);
        let key = signer.verifying_key();
        let data = |channel: &str| {
            let payload = serde_json::json!({"target":"win32-x64","version":"99.0.1-beta.3","channel":channel,
            "size":4,"sha256":hex::encode(Sha256::digest(b"test")),"expires":2000,
            "url":"https://github.com/OlziYT/olzi-media-helper/releases/download/v99.0.1-beta.3/olzi-media-helper-99.0.1-beta.3-win32-x64.exe"}).to_string();
            let signature = hex::encode(signer.sign(payload.as_bytes()).to_bytes());
            serde_json::to_vec(&serde_json::json!({"payload":payload,"signature":signature}))
                .unwrap()
        };
        assert!(
            verify_at(&data("beta"), &key, false, true, 1000)
                .flatten()
                .is_some()
        );
        assert!(verify_at(&data("beta"), &key, false, false, 1000).is_none());
        assert!(verify_at(&data("release"), &key, false, true, 1000).is_none());
        assert!(verify_at(&data("beta"), &key, true, true, 1000).is_none());
    }
    #[test]
    fn only_a_newer_signed_build_for_this_channel_can_run() {
        let signer = SigningKey::from_bytes(&[5; 32]);
        let key = signer.verifying_key();
        let data = |version: &str| {
            let payload =
                serde_json::json!({"target":"win32-x64","version":version,"channel":"preview",
                "size":4,"sha256":hex::encode(Sha256::digest(b"test")),"url":LOCAL,"expires":2000})
                .to_string();
            let signature = hex::encode(signer.sign(payload.as_bytes()).to_bytes());
            serde_json::json!({"payload":payload,"signature":signature}).to_string()
        };
        let signed = data("99.0.1");
        let verify = |data: &[u8], key: &VerifyingKey, preview| {
            verify_at(data, key, preview, false, 1000).flatten()
        };
        assert!(matches!(
            verify_at(
                data(env!("CARGO_PKG_VERSION")).as_bytes(),
                &key,
                true,
                false,
                1000
            ),
            Some(None)
        ));
        assert!(matches!(
            verify_at(data("0.0.1").as_bytes(), &key, true, false, 1000),
            Some(None)
        ));
        assert!(verify_at(signed.as_bytes(), &key, true, false, 2000).is_none());
        if !env!("CARGO_PKG_VERSION_PRE").is_empty() {
            assert!(super::key(false).is_none() && super::key(true).is_none());
        }
        assert!(verify(signed.as_bytes(), &key, false).is_none());
        assert!(verify(signed.replace("99.0.1", "99.0.2").as_bytes(), &key, true).is_none());
        assert!(verify(data(env!("CARGO_PKG_VERSION")).as_bytes(), &key, true).is_none());
        assert!(verify(data("0.0.1").as_bytes(), &key, true).is_none());
        for body in [b"test", b"fail"] {
            let mut file = tempfile::NamedTempFile::new().unwrap();
            file.write_all(body).unwrap();
            assert_eq!(
                validated(file, verify(signed.as_bytes(), &key, true).unwrap()).is_some(),
                body == b"test"
            );
        }
    }
}
