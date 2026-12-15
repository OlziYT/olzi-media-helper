//! Opt-in MCP over stdio. This process has no listening socket, web session,
//! update monitor or tray. Each tool owns its schema and argument validation.
#[path = "mcp_media.rs"]
mod downloads;

use crate::settings;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::mpsc;

pub(crate) const SERVER_NAME: &str = "olzi-media-helper";
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const MAX_LINE: usize = 64 * 1024;
type Job = Pin<Box<dyn Future<Output = Result<Value, &'static str>>>>;
struct Tool {
    name: &'static str,
    description: &'static str,
    schema: fn() -> Value,
    prepare: fn(Value, bool) -> Option<Job>,
}

fn tools() -> &'static [Tool] {
    &downloads::TOOLS
}

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Start,
    Negotiated,
    Ready,
}

#[derive(Default)]
struct Session {
    phase: Phase,
    active: Option<(Value, Job)>,
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn result(id: &Value, value: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":value})
}

fn response(id: &Value, outcome: Result<Value, &'static str>) -> Value {
    let text = match &outcome {
        Ok(value) => value.to_string(),
        Err(code) => code.to_string(),
    };
    result(
        id,
        json!({"content":[{"type":"text","text":text}], "isError":outcome.is_err()}),
    )
}

impl Session {
    fn request(&mut self, line: &[u8], preview: bool) -> Option<Value> {
        let Ok(msg) = serde_json::from_slice::<Value>(line) else {
            return Some(error(&Value::Null, -32700, "Parse error"));
        };
        let id = &msg["id"];
        if msg["jsonrpc"] != "2.0"
            || !msg["method"].is_string()
            || msg
                .get("id")
                .is_some_and(|id| !(id.is_string() || id.is_i64() || id.is_u64()))
        {
            return Some(error(&Value::Null, -32600, "Invalid request"));
        }
        let params = &msg["params"];
        let method = msg["method"].as_str()?;
        if id.is_null() {
            if method == "notifications/initialized" && self.phase == Phase::Negotiated {
                self.phase = Phase::Ready;
            }
            if method == "notifications/cancelled"
                && self
                    .active
                    .as_ref()
                    .is_some_and(|(active, _)| active == &params["requestId"])
            {
                // Dropping the future also drops the engine process and staging files.
                self.active = None;
            }
            return None;
        }
        let invalid = || error(id, -32602, "Invalid parameters");
        if msg.get("params").is_some_and(|p| !p.is_object()) {
            return Some(invalid());
        }
        Some(match method {
            "ping" => result(id, json!({})),
            "initialize" if self.phase == Phase::Start => {
                let Some(version) = params["protocolVersion"].as_str() else {
                    return Some(invalid());
                };
                let version = if VERSIONS.contains(&version) {
                    version
                } else {
                    VERSIONS[0]
                };
                self.phase = Phase::Negotiated;
                result(
                    id,
                    json!({
                        "protocolVersion": version, "capabilities": {"tools": {}},
                        "serverInfo": {"name":SERVER_NAME,"version":env!("CARGO_PKG_VERSION")}
                    }),
                )
            }
            _ if self.phase != Phase::Ready => error(id, -32002, "Not initialized"),
            "tools/list" => {
                let descriptors = tools().iter().map(|tool| json!({
                    "name":tool.name,"description":tool.description,"inputSchema":(tool.schema)()
                })).collect::<Vec<_>>();
                result(id, json!({"tools":descriptors}))
            }
            "tools/call" => {
                let Some(tool) = tools().iter().find(|t| params["name"] == t.name) else {
                    return Some(error(id, -32602, "Unknown tool"));
                };
                if self.active.is_some() {
                    return Some(response(id, Err("busy")));
                }
                let Some(job) = (tool.prepare)(params["arguments"].clone(), preview) else {
                    return Some(invalid());
                };
                self.active = Some((id.clone(), job));
                return None;
            }
            _ => error(id, -32601, "Method not found"),
        })
    }
}

fn send(value: Value) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{value}")?;
    output.flush()
}

fn read_lines(sender: mpsc::Sender<Vec<u8>>) {
    let mut input = io::stdin().lock();
    loop {
        let mut line = Vec::new();
        match input
            .by_ref()
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut line)
        {
            Ok(1..=MAX_LINE) => {
                if sender.blocking_send(line).is_err() {
                    break;
                }
            }
            _ => break,
        }
    }
}

#[tokio::main(flavor = "current_thread")]
pub async fn serve(preview: bool) -> Result<(), Box<dyn std::error::Error>> {
    if !settings::mcp_enabled(preview) {
        return Err("MCP is disabled in olzi Media Helper settings".into());
    }
    #[cfg(windows)]
    let activity = crate::activity::Activity::here()?.connect()?;
    let (sender, mut input) = mpsc::channel(8);
    std::thread::spawn(move || read_lines(sender));
    let mut session = Session::default();
    let mut check = tokio::time::interval(Duration::from_secs(1));
    loop {
        // Revoke open sessions, including operations awaiting network or FFmpeg.
        tokio::select! {
            biased;
            _ = check.tick() => {
                if !settings::mcp_enabled(preview) { break; }
                #[cfg(windows)]
                if session.active.is_none() && activity.check().is_err() { break; }
            },
            line = input.recv() => {
                let Some(line) = line else { break; };
                if !settings::mcp_enabled(preview) { break; }
                #[cfg(windows)]
                let running = session.active.is_some();
                let reply = session.request(&line, preview);
                #[cfg(windows)]
                match (running, &session.active) {
                    // The future has not been polled yet. Never start a tool
                    // after setup has acquired the exclusive work lock.
                    (false, Some((id, _))) if activity.begin().is_err() => {
                        send(response(id, Err("busy")))?;
                        break;
                    }
                    (true, None) => activity.finish()?, // cancellation
                    _ => {}
                }
                if let Some(reply) = reply { send(reply)?; }
            }
            outcome = async { session.active.as_mut().unwrap().1.as_mut().await }, if session.active.is_some() => {
                let (id, _) = session.active.take().unwrap();
                send(response(&id, outcome))?;
                #[cfg(windows)]
                activity.finish()?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handshake_limits_calls_and_cancellation_is_scoped() {
        let mut session = Session::default();
        let msg = |id: u8, method: &str, params: Value| {
            let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
            if id != 0 {
                msg["id"] = json!(id);
            }
            serde_json::to_vec(&msg).unwrap()
        };
        let list = msg(2, "tools/list", json!({}));
        assert_eq!(
            session.request(&list, true).unwrap()["error"]["code"],
            -32002
        );
        let init = msg(1, "initialize", json!({"protocolVersion":"2025-06-18"}));
        assert_eq!(
            session.request(&init, true).unwrap()["result"]["protocolVersion"],
            "2025-06-18"
        );
        assert!(
            session
                .request(&msg(0, "notifications/initialized", json!({})), true)
                .is_none()
        );
        assert_eq!(
            session.request(&list, true).unwrap()["result"]["tools"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let url = "https://www.youtube.com/watch?v=YE7VzlLtp-4";
        for args in [
            json!({"url":"file:///bad"}),
            json!({"url":url,"path":"test"}),
            json!({"url":url,"format":"exe"}),
            json!({"url":url,"all":true}),
        ] {
            let invalid = msg(
                3,
                "tools/call",
                json!({"name":"media_download","arguments":args}),
            );
            assert_eq!(
                session.request(&invalid, true).unwrap()["error"]["code"],
                -32602
            );
            assert!(session.active.is_none());
        }
        let call = msg(
            4,
            "tools/call",
            json!({"name":"media_download","arguments":{"url":url,"format":"mkv","all":true}}),
        );
        assert!(session.request(&call, true).is_none());
        assert_eq!(
            session.request(&call, true).unwrap()["result"]["isError"],
            true
        );
        for id in [5, 4] {
            assert!(
                session
                    .request(
                        &msg(0, "notifications/cancelled", json!({"requestId":id})),
                        true
                    )
                    .is_none()
            );
            assert_eq!(session.active.is_some(), id == 5);
        }
    }
}
