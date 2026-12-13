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
fn load(preview: bool) -> Stored {
    paths(preview)
        .ok()
        .and_then(|(path, _)| fs::read(path).ok())
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or(Stored {
            language: String::new(),
            beta: preview,
        })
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
    write(&config, &serde_json::to_vec(&data)?)?;
    if let Some(entry) = entry {
        write(&startup, entry.as_bytes())?;
    } else if startup.is_file() {
        fs::remove_file(startup)?;
    }
    Ok(())
}
pub(super) fn save(preview: bool, lang: usize, login: bool, policy: Updates) -> io::Result<()> {
    store(
        paths(preview)?,
        &std::env::current_exe()?,
        preview,
        login,
        Stored {
            language: LANGS[lang].to_owned(),
            beta: policy.beta,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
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
                },
            )
            .unwrap();
            let saved: Stored = serde_json::from_slice(&fs::read(&paths.0).unwrap()).unwrap();
            assert_eq!(saved.language, "fr");
            assert!(!saved.beta);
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
