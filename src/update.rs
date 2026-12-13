use crate::{Shared, settings};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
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

// A stable version sorts after every beta of the same version.
fn version(raw: &str) -> Option<([u32;3],bool,u32)> {
    fn number(value:&str) -> Option<u32> {
        let n = value.parse::<u32>().ok()?;
        (value == n.to_string()).then_some(n)
    }
    let (base,stable,serial) = match raw.split_once("-beta.") {
        Some((base,serial)) => (base,false,number(serial).filter(|n| *n>0)?),
        None => (raw,true,0)
    };
    let mut parts = base.split('.');
    let result = [number(parts.next()?)?, number(parts.next()?)?, number(parts.next()?)?];
    parts.next().is_none().then_some((result,stable,serial))
}

fn verify(data: &[u8], key: &VerifyingKey, preview: bool, beta: bool) -> Option<Release> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    verify_at(data, key, preview, beta, now)
}

fn verify_at(data: &[u8], key: &VerifyingKey, preview: bool, beta: bool, now: u64) -> Option<Release> {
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
        || item.expires <= now || item.expires > now.checked_add(31 * 86400)?
        || version(&item.version)? <= version(env!("CARGO_PKG_VERSION"))?
    {
        return None;
    }
    if item.version.contains('-') != beta { return None; }
    if preview {
        if beta || item.channel != "preview" || item.url != LOCAL {
            return None;
        }
    } else if item.channel != (if beta {"beta"} else {"release"}) || item.url != format!(
        "https://github.com/OlziYT/olzi-media-helper/releases/download/v{0}/olzi-media-helper-{0}-win32-x64.exe", item.version
    ) {
        return None;
    }
    Some(item)
}

fn staging(preview: bool) -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("olzi")
            .join("MediaUpdates")
            .join(if preview { "preview" } else { "release" }),
    )
}

fn fetch(preview: bool, policy: settings::Updates) -> Option<(tempfile::NamedTempFile, Release)> {
    let key = key(preview)?;
    let config = ureq::Agent::config_builder()
        .https_only(!preview)
        .max_redirects(if preview { 0 } else { 4 })
        .timeout_global(Some(Duration::from_secs(300)));
    let agent = if preview { config.proxy(None) } else { config }
        .build()
        .new_agent();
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
        verify(&bytes, &key, preview, beta)
    };
    let stable = manifest(&url, false);
    let beta = if policy.beta && !preview { manifest(BETA, true) } else { None };
    let item = stable.into_iter().chain(beta).max_by_key(|r| version(&r.version))?;
    if settings::updates(preview) != policy { return None; }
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
            if settings::updates(preview) != policy {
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
    let mut hash = Sha256::new();
    if io::copy(&mut locked, &mut hash).ok()? != item.size
        || hex::encode(hash.finalize()) != item.sha256
    {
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

pub async fn monitor(app: Shared) {
    let preview = app.local_desktop;
    if key(preview).is_none() {
        return;
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    clean_installers(preview);
    loop {
        tokio::time::sleep(Duration::from_secs(30)).await;
        let policy = settings::updates(preview);
        if !policy.automatic || !settings::due(preview, policy) || !app.work.lock().await.can_update() {
            continue;
        }
        if !settings::record_check(preview, policy) { continue; }
        let Ok(Some((file, item))) = tokio::task::spawn_blocking(move || fetch(preview, policy)).await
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
            let mut work = app.work.lock().await;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            if work.stopping || settings::updates(preview) != policy || !now.is_ok_and(|t|t.as_secs() < expires) {
                break;
            }
            if work.can_update() {
                let started = std::process::Command::new(&path)
                    .args(["/S", "/UPDATE"])
                    .spawn();
                if started.is_ok() {
                    work.stopping = true;
                    drop(lock);
                    let _ = path.keep();
                    app.stop.notify_one();
                    return;
                }
                break;
            }
            drop(work);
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
        let signer = SigningKey::from_bytes(&[5;32]);
        let key = signer.verifying_key();
        let data = |channel:&str| {
            let payload = serde_json::json!({"target":"win32-x64","version":"99.0.1-beta.3","channel":channel,
            "size":4,"sha256":hex::encode(Sha256::digest(b"test")),"expires":2000,
            "url":"https://github.com/OlziYT/olzi-media-helper/releases/download/v99.0.1-beta.3/olzi-media-helper-99.0.1-beta.3-win32-x64.exe"}).to_string();
            let signature = hex::encode(signer.sign(payload.as_bytes()).to_bytes());
            serde_json::to_vec(&serde_json::json!({"payload":payload,"signature":signature})).unwrap()
        };
        assert!(verify_at(&data("beta"), &key,false,true,1000).is_some());
        assert!(verify_at(&data("beta"), &key,false,false,1000).is_none());
        assert!(verify_at(&data("release"), &key,false,true,1000).is_none());
        assert!(verify_at(&data("beta"), &key,true,true,1000).is_none());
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
        let verify = |data: &[u8], key: &VerifyingKey, preview| verify_at(data,key,preview,false,1000);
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
