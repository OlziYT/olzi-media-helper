//! Install the pinned media tools in a per-user cache on first launch.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "linux")]
const TARGET: &str = "linux-x64";
#[cfg(target_os = "macos")]
const TARGET: &str = "darwin-arm64";
const LOCK: &str = include_str!("../runtime-lock.json");
type Pins = BTreeMap<String, String>;

#[derive(Deserialize)]
struct Lock {
    #[serde(rename = "unixExecutableSha256")]
    digests: BTreeMap<String, Pins>,
    targets: BTreeMap<String, Vec<Asset>>,
}
#[derive(Deserialize)]
struct Asset {
    url: String,
    sha256: String,
    files: Pins,
}

fn matches(path: &Path, digest: &str) -> bool {
    let Ok(mut input) = File::open(path) else { return false };
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut hash).is_ok() && hex::encode(hash.finalize()) == digest
}

pub fn prepare() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let lock: Lock = serde_json::from_str(LOCK)?;
    let parent = dirs::data_local_dir().ok_or("Missing user directory")?.join("dev.olzi.media-helper");
    fs::create_dir_all(&parent)?;
    let bundle = parent.join(format!("engines-{}", &hex::encode(Sha256::digest(LOCK.as_bytes()))[..16]));
    let valid = |root: &Path| lock.digests[TARGET].iter().all(|(name, hash)| matches(&root.join(name), hash));
    if valid(&bundle) { return Ok(bundle); }
    let stage = tempfile::tempdir_in(&parent)?;
    let files = stage.path().join("engines");
    fs::create_dir(&files)?;
    for item in &lock.targets[TARGET] {
        let archive = stage.path().join("download");
        let status = Command::new("/usr/bin/curl")
            .args(["-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                "--max-time", "300", "--max-filesize", "268435456", "--output"])
            .arg(&archive).arg(&item.url).status()?;
        if !status.success() || !matches(&archive, &item.sha256) {
            return Err("Engine download or checksum failed".into());
        }
        for (name, member) in &item.files {
            let path = files.join(name);
            if member.is_empty() {
                fs::copy(&archive, &path)?;
            } else {
                let status = Command::new("/usr/bin/unzip").arg("-p").arg(&archive).arg(member)
                    .stdout(File::create(&path)?).status()?;
                if !status.success() { return Err("Engine extraction failed".into()); }
            }
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        }
    }
    if !valid(&files) { return Err("Engine verification failed".into()); }
    if bundle.exists() && !valid(&bundle) {
        fs::rename(&bundle, stage.path().join("invalid"))?;
    }
    if let Err(e) = fs::rename(&files, &bundle) {
        if !valid(&bundle) { return Err(e.into()); }
    }
    Ok(bundle)
}
