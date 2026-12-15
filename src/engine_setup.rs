//! Windows online installer. Inputs are fixed at build time.
use serde::Deserialize;
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
struct Lock {
    #[serde(rename = "windowsExecutableSha256")]
    digests: BTreeMap<String, String>,
    targets: BTreeMap<String, Vec<Asset>>,
}

#[derive(Deserialize)]
struct Asset {
    url: String,
    sha256: String,
    files: BTreeMap<String, String>,
}

fn verify(path: &Path, expected: &str) -> Result<()> {
    let (_, digest) = crate::sha256(File::open(path)?)?;
    if digest != expected {
        return Err("Engine checksum mismatch".into());
    }
    Ok(())
}

// A legacy preview can keep an old stdio process alive. Reuse its engines
// only if all four files match this release's pinned executable digests.
pub fn same_engines(base: &Path) -> bool {
    let Ok(lock) = serde_json::from_str::<Lock>(include_str!("../runtime-lock.json")) else {
        return false;
    };
    lock.digests.len() == 4 && lock.digests.iter().all(|(name, digest)| {
        verify(&base.join("engines").join(name), digest).is_ok()
    })
}

pub fn prepare() -> Result<()> {
    let lock: Lock = serde_json::from_str(include_str!("../runtime-lock.json"))?;
    let exe = std::env::current_exe()?;
    let base = exe.parent().ok_or("Missing setup directory")?;
    let stage = tempfile::tempdir_in(base)?;
    let engines = stage.path().join("engines");
    fs::create_dir(&engines)?;
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(300)))
        .build()
        .new_agent();
    for asset in &lock.targets["win32-x64"] {
        let archive = stage.path().join("archive");
        let mut response = agent.get(&asset.url).call()?;
        if response.status() != 200 {
            return Err("Engine download failed".into());
        }
        let mut reader = response.body_mut().as_reader().take(256 * 1024 * 1024);
        io::copy(&mut reader, &mut File::create(&archive)?)?;
        verify(&archive, &asset.sha256)?;
        for (name, member) in &asset.files {
            let path = engines.join(name);
            if member.is_empty() {
                fs::copy(&archive, &path)?;
            } else {
                let tar = std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?;
                let status = Command::new(Path::new(&tar).join("System32").join("tar.exe"))
                    .arg("-xOf")
                    .arg(&archive)
                    .arg(member)
                    .stdout(File::create(&path)?)
                    .creation_flags(0x08000000) // CREATE_NO_WINDOW for the graphical installer
                    .status()?;
                if !status.success() {
                    return Err("Archive extraction failed".into());
                }
            }
        }
    }
    for (name, digest) in &lock.digests {
        verify(&engines.join(name), digest)?;
    }
    fs::rename(engines, base.join("engines"))?;
    Ok(())
}

#[test]
fn rejects_changed_download() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("fixture");
    let digest = hex::encode(Sha256::digest(b"original"));
    fs::write(&file, b"original").unwrap();
    verify(&file, &digest).unwrap();
    fs::write(&file, b"changed").unwrap();
    assert!(verify(&file, &digest).is_err());
}
