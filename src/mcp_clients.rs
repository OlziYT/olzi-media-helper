//! User-scoped stdio registration, reachable only from native settings.
//! Discovery checks known paths. It never runs a client or reads its settings.
use crate::mcp::SERVER_NAME;
use serde::Deserializer;
use serde::de::{MapAccess, Visitor};
use serde_json::{Value, json, value::RawValue};
use std::{
    env, fmt, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[cfg(test)]
#[path = "mcp_clients_tests.rs"]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Client {
    Codex,
    Claude,
    Cursor,
    Copilot,
    CodeLocal,
    Generic,
}
use Client::*;
const LEGACY_NAME: &str = "olzi";

pub(super) struct Target {
    pub client: Client,
    pub path: Option<PathBuf>,
    pub detected: bool,
}

impl Client {
    pub fn name(self) -> &'static str {
        match self {
            Codex => "Codex",
            Claude => "Claude Code",
            Cursor => "Cursor",
            Copilot => "VS Code · Copilot Global",
            CodeLocal => "VS Code · Local",
            Generic => "JSON · mcpServers",
        }
    }

    fn key(self) -> &'static str {
        if self == CodeLocal {
            "servers"
        } else {
            "mcpServers"
        }
    }
}

fn on_path(name: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .any(|p| {
            if cfg!(windows) {
                ["exe", "cmd", "bat", "ps1"]
                    .iter()
                    .any(|ext| p.join(format!("{name}.{ext}")).is_file())
            } else {
                p.join(name).is_file()
            }
        })
}

pub(super) fn detect() -> Vec<Target> {
    discover(
        dirs::home_dir(),
        dirs::config_dir(),
        |key| env::var_os(key),
        on_path,
    )
}

fn discover(
    home: Option<PathBuf>,
    config: Option<PathBuf>,
    read_env: impl Fn(&str) -> Option<std::ffi::OsString>,
    on_path: impl Fn(&str) -> bool,
) -> Vec<Target> {
    let user = |name: &str| home.as_ref().map(|p| p.join(name));
    let app = |name: &str| config.as_ref().map(|p| p.join(name));
    let root = |var: &str, fallback: &str| match read_env(var).filter(|v| !v.is_empty()) {
        Some(dir) => Some(PathBuf::from(dir)).filter(|p| p.is_absolute()),
        None => user(fallback),
    };
    let codex = root("CODEX_HOME", ".codex");
    let copilot = root("COPILOT_HOME", ".copilot");
    let claude = root("CLAUDE_CONFIG_DIR", ".claude");
    let claude_file = if read_env("CLAUDE_CONFIG_DIR").is_some_and(|s| !s.is_empty()) {
        claude.as_ref().map(|p| p.join(".claude.json"))
    } else {
        user(".claude.json")
    };
    let exists = |dir: &Option<PathBuf>| dir.as_ref().is_some_and(|p| p.is_dir());
    let code = app("Code/User");
    let clients = [
        (
            Codex,
            exists(&codex) || on_path("codex"),
            codex.map(|p| p.join("config.toml")),
        ),
        (Claude, exists(&claude) || on_path("claude"), claude_file),
        (
            Cursor,
            exists(&user(".cursor")) || exists(&app("Cursor/User")) || on_path("cursor"),
            user(".cursor/mcp.json"),
        ),
        (
            Copilot,
            exists(&copilot) || exists(&code) || on_path("code") || on_path("copilot"),
            copilot.map(|p| p.join("mcp-config.json")),
        ),
        // Only offer the legacy profile automatically when already in use.
        (CodeLocal, false, code.map(|p| p.join("mcp.json"))),
        (Generic, false, None),
    ];
    clients
        .into_iter()
        .map(|(client, marker, path)| Target {
            client,
            detected: path.as_ref().is_some_and(|p| marker || p.is_file()),
            path,
        })
        .collect()
}

pub(super) struct Server {
    command: String,
    flag: &'static str,
}

impl Server {
    pub fn current(preview: bool) -> Option<Self> {
        let path = env::current_exe().ok()?;
        let command = path.to_str()?.to_owned();
        if !path.is_absolute() || command.chars().any(char::is_control) || command.contains("${") {
            return None;
        }
        Some(Self {
            command,
            flag: if preview { "--mcp-preview" } else { "--mcp" },
        })
    }

    fn entry(&self, client: Client) -> Value {
        let mut entry = json!({"command": self.command, "args": [self.flag]});
        if matches!(client, Claude | CodeLocal | Copilot) {
            entry["type"] = json!("stdio");
        }
        entry
    }

    pub fn snippet(&self, client: Client) -> String {
        if client == Codex {
            // Basic TOML strings and JSON use the same path escaping here.
            return format!(
                "[mcp_servers.{SERVER_NAME}]\ncommand = {}\nargs = [\"{}\"]\ntool_timeout_sec = 3000",
                json!(self.command),
                self.flag
            );
        }
        serde_json::to_string_pretty(&json!({(client.key()): {(SERVER_NAME): self.entry(client)}}))
            .unwrap()
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Outcome {
    Added,
    Renamed,
    Present,
    Conflict,
    Invalid,
    Failed,
}
use Outcome::*;

// Locate the exact JSON object to extend without reserializing other servers,
// account data, large numbers, or unrelated settings. Reject ambiguous keys.
struct Field<'a>(&'a str);
impl<'de> Visitor<'de> for Field<'_> {
    type Value = (bool, Option<&'de RawValue>);
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("object")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut empty = true;
        let mut found = None;
        while let Some((key, value)) = map.next_entry::<String, &'de RawValue>()? {
            empty = false;
            if key == self.0 && found.replace(value).is_some() {
                return Err(serde::de::Error::custom("duplicate key"));
            }
        }
        Ok((empty, found))
    }
}
fn field<'a>(text: &'a str, key: &str) -> Result<(bool, Option<&'a RawValue>), Outcome> {
    let mut de = serde_json::Deserializer::from_str(text);
    let result = (&mut de).deserialize_map(Field(key)).map_err(|_| Invalid)?;
    de.end().map_err(|_| Invalid)?;
    Ok(result)
}

fn merge_json(input: &str, server: &Server, client: Client) -> Result<(String, Outcome), Outcome> {
    let key = client.key();
    let (empty, group) = field(input, key)?;
    let entry = server.entry(client);
    let (object, empty, new_field, indent) = if let Some(raw) = group {
        let (empty, existing) = field(raw.get(), SERVER_NAME)?;
        let (_, legacy) = field(raw.get(), LEGACY_NAME)?;
        let matches = |value: &RawValue| -> Result<bool, Outcome> {
            let item: Value = serde_json::from_str(value.get()).map_err(|_| Invalid)?;
            Ok(item["command"] == server.command
                && item["args"] == entry["args"]
                && item.get("type").is_none_or(|v| v == "stdio")
                && item["disabled"] != true)
        };
        if let Some(current) = existing {
            return Err(if matches(current)? { Present } else { Conflict });
        }
        if let Some(old) = legacy {
            if !matches(old)? {
                return Err(Conflict);
            }
            // Locate the key immediately before the borrowed value, not a string
            // with the same spelling elsewhere in this user's configuration.
            let offset = old.get().as_ptr() as usize - input.as_ptr() as usize;
            let prefix = input[..offset]
                .trim_end()
                .strip_suffix(':')
                .ok_or(Invalid)?
                .trim_end();
            let start = prefix.strip_suffix("\"olzi\"").ok_or(Invalid)?.len();
            let mut next = input.to_owned();
            next.replace_range(start..prefix.len(), &format!("\"{SERVER_NAME}\""));
            field(&next, key)?;
            return Ok((next, Renamed));
        }
        (
            raw.get(),
            empty,
            format!("\"{SERVER_NAME}\": {entry}"),
            "    ",
        )
    } else {
        (
            input.trim_start(),
            empty,
            format!("\"{key}\": {{\"{SERVER_NAME}\": {entry}}}"),
            "  ",
        )
    };
    let start = object.as_ptr() as usize - input.as_ptr() as usize + 1;
    let comma = if empty { "" } else { "," };
    let nl = if input.contains("\r\n") { "\r\n" } else { "\n" };
    let mut next = input.to_owned();
    next.insert_str(start, &format!("{nl}{indent}{new_field}{comma}"));
    field(&next, key)?;
    Ok((next, Added))
}

fn merge_toml(input: &str, server: &Server) -> Result<(String, Outcome), Outcome> {
    let doc = toml_edit::Document::parse(input).map_err(|_| Invalid)?;
    if let Some(section) = doc.as_table().get("mcp_servers") {
        let table = section.as_table_like().ok_or(Invalid)?;
        let current = table.get(SERVER_NAME);
        if let Some(item) = current.or_else(|| table.get(LEGACY_NAME)) {
            let args = item.get("args").and_then(|v| v.as_array());
            if item.get("command").and_then(|v| v.as_str()) != Some(server.command.as_str())
                || !args.is_some_and(|a| {
                    a.len() == 1 && a.get(0).and_then(|v| v.as_str()) == Some(server.flag)
                })
                || item.get("enabled").and_then(|v| v.as_bool()) == Some(false)
            {
                return Err(Conflict);
            }
            if current.is_some() {
                return Err(Present);
            }
            let span = table
                .key(LEGACY_NAME)
                .and_then(|key| key.span())
                .ok_or(Invalid)?;
            let mut next = input.to_owned();
            next.replace_range(span, SERVER_NAME);
            // Reject split tables instead of leaving child settings on the old name.
            let updated = toml_edit::Document::parse(next.as_str()).map_err(|_| Invalid)?;
            let servers = updated.as_table().get("mcp_servers").ok_or(Invalid)?;
            if servers.get(LEGACY_NAME).is_some() || servers.get(SERVER_NAME).is_none() {
                return Err(Invalid);
            }
            return Ok((next, Renamed));
        }
    }
    let nl = if input.contains("\r\n") { "\r\n" } else { "\n" };
    let block = server.snippet(Codex).replace('\n', nl);
    let next = format!("{input}{nl}{block}{nl}");
    toml_edit::Document::parse(next.as_str()).map_err(|_| Invalid)?;
    Ok((next, Added))
}

const MAX_CONFIG: u64 = 8 * 1024 * 1024;

fn register(path: &Path, client: Client, server: &Server) -> Result<Outcome, Outcome> {
    if !path.is_absolute() || client == Generic {
        return Err(Invalid);
    }
    let parent = path.parent().ok_or(Invalid)?;
    let io_err = |_: io::Error| Failed;
    fs::create_dir_all(parent).map_err(io_err)?;
    if fs::symlink_metadata(parent)
        .map_err(io_err)?
        .file_type()
        .is_symlink()
    {
        return Err(Invalid);
    }
    let mut input = String::new();
    let existing = match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() || meta.permissions().readonly() || meta.len() > MAX_CONFIG {
                return Err(Invalid);
            }
            let mut file = fs::File::options()
                .read(true)
                .write(true)
                .open(path)
                .map_err(io_err)?;
            file.try_lock().map_err(|_| Failed)?;
            (&mut file)
                .take(MAX_CONFIG + 1)
                .read_to_string(&mut input)
                .map_err(io_err)?;
            if input.len() as u64 != meta.len() {
                return Err(Failed);
            }
            Some((file, meta))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return Err(Failed),
    };
    let content = input.strip_prefix('\u{feff}').unwrap_or(&input);
    let (mut next, outcome) = if content.trim().is_empty() {
        (server.snippet(client) + "\n", Added)
    } else if client == Codex {
        merge_toml(content, server)?
    } else {
        merge_json(content, server, client)?
    };
    if content.len() != input.len() {
        next.insert(0, '\u{feff}');
    }
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(io_err)?;
    tmp.write_all(next.as_bytes()).map_err(io_err)?;
    tmp.as_file().sync_all().map_err(io_err)?;
    if let Some((_lock, meta)) = existing {
        let now = fs::symlink_metadata(path).map_err(io_err)?;
        if !now.is_file()
            || now.len() != meta.len()
            || now.modified().map_err(io_err)? != meta.modified().map_err(io_err)?
        {
            return Err(Failed);
        }
        replace(tmp, path).map_err(io_err)?;
    } else {
        tmp.persist_noclobber(path).map_err(|_| Failed)?;
    }
    Ok(outcome)
}

#[cfg(not(windows))]
fn replace(tmp: tempfile::NamedTempFile, path: &Path) -> io::Result<()> {
    tmp.persist(path)?;
    Ok(())
}

#[cfg(windows)]
fn replace(tmp: tempfile::NamedTempFile, path: &Path) -> io::Result<()> {
    use windows::{Win32::Storage::FileSystem::ReplaceFileW, core::HSTRING};
    // Keep the original file's Windows access controls.
    let tmp = tmp.into_temp_path();
    unsafe {
        ReplaceFileW(
            &HSTRING::from(path.as_os_str()),
            &HSTRING::from(tmp.as_os_str()),
            None,
            Default::default(),
            None,
            None,
        )
        .map_err(io::Error::other)
    }
}

impl Target {
    pub fn install(&self, server: &Server) -> Outcome {
        let Some(path) = &self.path else {
            return Invalid;
        };
        if !self.detected {
            return Invalid;
        }
        register(path, self.client, server).unwrap_or_else(|status| status)
    }
}
