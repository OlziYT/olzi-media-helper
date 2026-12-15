use super::*;

fn server() -> Server {
    Server {
        command: r"C:\Utilisateurs\Été & hiver\olzi Media Helper.exe".into(),
        flag: "--mcp-preview",
    }
}

#[test]
fn global_paths_and_formats_match_the_monitored_profiles() {
    let profiles: Value =
        serde_json::from_str(include_str!("../packaging/mcp-clients.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let probe = || {
        discover(
            Some(home.into()),
            Some(home.join("config")),
            |_| None,
            |_| false,
        )
    };
    assert!(probe().iter().all(|t| !t.detected));
    assert_eq!(home.read_dir().unwrap().count(), 0);
    for (client, id) in [
        (Codex, "codex"),
        (Claude, "claude"),
        (Cursor, "cursor"),
        (Copilot, "copilot"),
    ] {
        let profile = &profiles[id];
        let path = home.join(profile["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let snippet = server().snippet(client);
        fs::write(&path, &snippet).unwrap();
        let target = probe().into_iter().find(|t| t.client == client).unwrap();
        assert!(target.detected);
        assert_eq!(target.path.as_ref(), Some(&path));
        let key = profile["key"].as_str().unwrap();
        if client == Codex {
            assert!(
                toml_edit::Document::parse(&snippet)
                    .unwrap()
                    .as_table()
                    .contains_key(key)
            );
        } else {
            assert!(
                serde_json::from_str::<Value>(&snippet).unwrap()[key]["olzi-media-helper"]
                    .is_object()
            );
        }
    }
}

#[test]
fn overrides_and_legacy_profiles_are_scoped_to_the_current_user() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    fs::create_dir_all(config.join("Code/User")).unwrap();
    fs::write(config.join("Code/User/mcp.json"), "{}").unwrap();
    let targets = discover(
        Some(dir.path().into()),
        Some(config.clone()),
        |name| Some(dir.path().join(name).into()),
        |_| true,
    );
    for (client, path) in [
        (Codex, "CODEX_HOME/config.toml"),
        (Claude, "CLAUDE_CONFIG_DIR/.claude.json"),
        (Copilot, "COPILOT_HOME/mcp-config.json"),
        (CodeLocal, "config/Code/User/mcp.json"),
    ] {
        let target = targets.iter().find(|t| t.client == client).unwrap();
        assert!(target.detected);
        assert_eq!(target.path, Some(dir.path().join(path)));
    }
    assert!(targets.iter().all(|t| t.client != Generic || !t.detected));
}

#[test]
fn snippets_and_registration_use_the_same_executable_and_arguments() {
    for client in [Codex, Claude, Cursor, Copilot, CodeLocal] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile/config");
        let s = server();
        let mut target = Target {
            client,
            path: Some(path.clone()),
            detected: false,
        };
        assert_eq!(target.install(&s), Invalid);
        assert!(!path.exists());
        target.detected = true;
        assert_eq!(target.install(&s), Added);
        let input = fs::read_to_string(&path).unwrap();
        assert_eq!(input.trim(), s.snippet(client));
        assert_eq!(target.install(&s), Present);
        assert_eq!(fs::read_to_string(&path).unwrap(), input);
        if client == Codex {
            let doc = toml_edit::Document::parse(&input).unwrap();
            let entry = &doc.as_table()["mcp_servers"]["olzi-media-helper"];
            assert_eq!(entry["command"].as_str(), Some(s.command.as_str()));
            assert_eq!(entry["tool_timeout_sec"].as_integer(), Some(3000));
        } else {
            let data: Value = serde_json::from_str(&input).unwrap();
            let key = if client == CodeLocal {
                "servers"
            } else {
                "mcpServers"
            };
            assert_eq!(data[key]["olzi-media-helper"]["command"], s.command);
            assert_eq!(
                data[key]["olzi-media-helper"]["args"],
                json!(["--mcp-preview"])
            );
        }
        let stable = Server { flag: "--mcp", ..s };
        assert_eq!(target.install(&stable), Conflict);
        assert_eq!(fs::read_to_string(&path).unwrap(), input);
    }
}

#[test]
fn merges_without_reserializing_unrelated_client_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client");
    for (client, input) in [
        (
            Claude,
            "\u{feff}  {\"account\": 1234567890123456789012345, \"mcpServers\": { \"other\": {} }}\r\n",
        ),
        (Cursor, " {\n \"key\" : 1e99 } "),
        (Copilot, r#"{"mcpServers":{}}"#),
        (CodeLocal, r#"{"servers": {"name": {"args":["}"]}}}"#),
        (
            Codex,
            "# Keep my comments\r\n[mcp_servers.other]\r\ncommand = 'tool'\r\n",
        ),
    ] {
        fs::write(&path, input).unwrap();
        assert_eq!(register(&path, client, &server()), Ok(Added));
        let next = fs::read_to_string(&path).unwrap();
        if client == Codex {
            assert!(next.starts_with(input));
        } else {
            let i = next
                .bytes()
                .zip(input.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            assert!(next.ends_with(&input[i..]));
        }
        assert_eq!(register(&path, client, &server()), Err(Present));
    }
}

#[test]
fn upgrades_only_the_legacy_key_and_is_idempotent() {
    let s = server();
    let dir = tempfile::tempdir().unwrap();
    for client in [Codex, Claude, Cursor, Copilot, CodeLocal] {
        let path = dir.path().join("client");
        let expected = if client == Codex {
            format!(
                "# [mcp_servers.olzi]\n{}\ncustom = 'olzi'\n",
                s.snippet(client)
            )
        } else {
            format!(
                "{{\"olzi\": 123, \"{}\": {{\"other\":{{}}, \"olzi-media-helper\" : {} }} }}",
                client.key(),
                s.entry(client)
            )
        };
        let expected = format!("\u{feff}{}", expected.replace('\n', "\r\n"));
        let old = expected.replace(SERVER_NAME, LEGACY_NAME);
        fs::write(&path, old).unwrap();
        assert_eq!(register(&path, client, &s), Ok(Renamed));
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(register(&path, client, &s), Err(Present));
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }
}

#[test]
fn conflicting_names_and_split_settings_are_never_overwritten() {
    let s = server();
    let old = s.snippet(Codex).replace(SERVER_NAME, LEGACY_NAME);
    for (client, input) in [
        (Codex, format!("{old}\n[mcp_servers.olzi.env]\nA='1'\n")),
        (
            Codex,
            format!("{old}\n[mcp_servers.olzi-media-helper]\ncommand='other'"),
        ),
        (
            Claude,
            json!({"mcpServers":{"olzi":s.entry(Claude),"olzi-media-helper":{"command":"other"}}})
                .to_string(),
        ),
        (
            Cursor,
            json!({"mcpServers":{"olzi":{"command":"other","args":["--mcp-preview"]}}}).to_string(),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("client");
        fs::write(&path, &input).unwrap();
        assert!(matches!(
            register(&path, client, &s),
            Err(Conflict | Invalid)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), input);
    }
}

#[test]
fn conflicts_errors_and_ambiguous_documents_are_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client");
    for (client, input) in [
        (Codex, "[mcp_servers.olzi]\nenabled = false\n"),
        (Codex, "mcp_servers = 34"),
        (Codex, "mcp_servers = { other = {} }"),
        (Claude, "{\"mcpServers\": { \"olzi\":null }}"),
        (Cursor, r#"{"mcpServers":{}, "mcp\u0053ervers":{}}"#),
        (Copilot, "{\"mcpServers\":null}"),
        (CodeLocal, "{\"servers\":[]}"),
        (Cursor, "{}{}"),
        (Claude, "{bad"),
    ] {
        fs::write(&path, input).unwrap();
        assert!(matches!(
            register(&path, client, &server()),
            Err(Invalid | Conflict)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), input);
    }
    fs::write(&path, "{}").unwrap();
    let file = fs::File::options()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    file.try_lock().unwrap();
    assert_eq!(register(&path, Claude, &server()), Err(Failed));
    drop(file);
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn symlinked_configs_are_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("client");
    let other = dir.path().join("other");
    fs::write(&other, "{}").unwrap();
    std::os::unix::fs::symlink(&other, &path).unwrap();
    assert_eq!(register(&path, Claude, &server()), Err(Invalid));
    assert!(path.is_symlink());
    assert_eq!(fs::read_to_string(&other).unwrap(), "{}");
}
