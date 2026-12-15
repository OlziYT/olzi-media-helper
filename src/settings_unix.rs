use super::{LANGS, Updates};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Stored {
    language: String,
    beta: bool,
    #[serde(default)]
    mcp: bool,
    #[serde(default)]
    folder: String,
}

fn paths(preview: bool) -> io::Result<(PathBuf, PathBuf)> {
    let id = if preview {
        "dev.olzi.media-helper.preview"
    } else {
        "dev.olzi.media-helper"
    };
    let config = dirs::config_dir().ok_or_else(|| io::Error::other("Missing config directory"))?;
    #[cfg(target_os = "macos")]
    let startup = dirs::home_dir()
        .ok_or_else(|| io::Error::other("Missing home directory"))?
        .join("Library/LaunchAgents")
        .join(format!("{id}.plist"));
    #[cfg(target_os = "linux")]
    let startup = config.join("autostart").join(format!("{id}.desktop"));
    Ok((config.join(id).join("preferences.json"), startup))
}
fn read(preview: bool) -> io::Result<Stored> {
    let data = fs::read(paths(preview)?.0)?;
    Ok(serde_json::from_slice(&data)?)
}
fn load(preview: bool) -> Stored {
    read(preview).unwrap_or(Stored {
        language: String::new(),
        beta: preview,
        mcp: false,
        folder: String::new(),
    })
}
pub(super) fn folder(preview: bool) -> io::Result<String> {
    match read(preview) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other.map(|prefs| prefs.folder),
    }
}

pub(super) fn pick_folder(initial: &str) -> io::Result<Option<String>> {
    use std::process::Command;
    #[cfg(target_os = "linux")]
    let mut command = if Path::new("/usr/bin/zenity").is_file() {
        let mut cmd = Command::new("/usr/bin/zenity");
        cmd.args(["--file-selection", "--directory"]);
        cmd
    } else {
        let mut cmd = Command::new("/usr/bin/kdialog");
        cmd.arg("--getexistingdirectory");
        cmd
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = Command::new("/usr/bin/osascript");
        cmd.args(["-e", "POSIX path of (choose folder)"]);
        cmd
    };
    if let Ok(dir) = super::folder_path(initial)
        && dir.is_dir()
    {
        command.current_dir(dir);
    }
    let output = command.output()?;
    if !output.status.success() {
        return Ok(None);
    }
    let path = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    Ok(Some(path.strip_suffix('\n').unwrap_or(&path).to_owned()))
}
pub fn mcp_enabled(preview: bool) -> bool {
    load(preview).mcp
}
pub fn language(preview: bool) -> usize {
    let stored = load(preview);
    LANGS
        .iter()
        .position(|&s| s == stored.language)
        .unwrap_or_default()
}
pub(super) fn updates(preview: bool) -> Updates {
    Updates {
        automatic: false,
        beta: load(preview).beta,
        hours: 24,
    }
}

fn startup_entry(preview: bool, exe: &Path) -> io::Result<String> {
    let executable = exe
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or_else(|| io::Error::other("Unsupported application path"))?;
    let arg = if preview {
        "--background-preview"
    } else {
        "--background"
    };
    #[cfg(target_os = "linux")]
    {
        // The desktop entry parser unescapes strings before parsing argv.
        let escaped = executable
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('`', "\\`")
            .replace('$', "\\$")
            .replace('%', "%%")
            .replace('\\', "\\\\");
        Ok(format!(
            "[Desktop Entry]\nType=Application\nName=olzi Media Helper\nExec=\"{escaped}\" {arg}\nTerminal=false\n"
        ))
    }
    #[cfg(target_os = "macos")]
    {
        let path = executable
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let id = if preview {
            "dev.olzi.media-helper.preview"
        } else {
            "dev.olzi.media-helper"
        };
        Ok(format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{id}</string>
<key>ProgramArguments</key><array><string>{path}</string><string>{arg}</string></array>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
        ))
    }
}
pub(super) fn login_enabled(preview: bool) -> bool {
    paths(preview).ok().is_some_and(|(_, path)| path.is_file())
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing directory"))?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.persist(path)?;
    Ok(())
}
fn store(
    files: (PathBuf, PathBuf),
    exe: &Path,
    preview: bool,
    login: bool,
    data: Stored,
) -> io::Result<()> {
    let (config, startup) = files;
    let entry = if login {
        Some(startup_entry(preview, exe)?)
    } else {
        None
    };
    if let Some(entry) = entry {
        write(&startup, entry.as_bytes())?;
    } else if startup.is_file() {
        fs::remove_file(startup)?;
    }
    // A login-setting failure must not leave a new MCP opt-in behind.
    write(&config, &serde_json::to_vec(&data)?)
}
pub(super) fn save(preview: bool, prefs: &super::Preferences) -> io::Result<()> {
    store(
        paths(preview)?,
        &std::env::current_exe()?,
        preview,
        prefs.login,
        Stored {
            language: LANGS[prefs.language].to_owned(),
            beta: prefs.updates.beta,
            mcp: prefs.mcp,
            folder: prefs.folder.clone(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_preferences_do_not_enable_mcp() {
        let old: Stored = serde_json::from_str(r#"{"language":"fr","beta":true}"#).unwrap();
        assert!(!old.mcp);
        assert!(old.folder.is_empty());
    }
    #[test]
    fn user_startup_is_opt_in_and_reversible_in_a_sandbox() {
        let dir = tempfile::tempdir().unwrap();
        let paths = (dir.path().join("cfg/prefs"), dir.path().join("login/start"));
        let exe = Path::new("/test/Media & $Helper 100%/olzi");
        for login in [false, true, false] {
            store(
                paths.clone(),
                exe,
                true,
                login,
                Stored {
                    language: "fr".into(),
                    beta: false,
                    mcp: login,
                    folder: "/tmp/vidéos".into(),
                },
            )
            .unwrap();
            let saved: Stored = serde_json::from_slice(&fs::read(&paths.0).unwrap()).unwrap();
            assert_eq!(saved.language, "fr");
            assert!(!saved.beta);
            assert_eq!(saved.mcp, login);
            assert_eq!(saved.folder, "/tmp/vidéos");
            assert_eq!(paths.1.exists(), login);
            if login {
                let entry = fs::read_to_string(&paths.1).unwrap();
                assert!(entry.contains("--background-preview"));
                #[cfg(target_os = "linux")]
                assert!(entry.contains("100%%"));
                #[cfg(target_os = "macos")]
                assert!(entry.contains("&amp;"));
            }
        }
        assert!(startup_entry(true, Path::new("bad\npath")).is_err());
    }
}
