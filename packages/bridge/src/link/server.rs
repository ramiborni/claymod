//! The native host's side of the local link: one JSON request per line from `claymod-bridge mcp`,
//! one JSON answer per line. Every request carries the token from a user-only file.

use super::paths::LinkPaths;
use crate::protocol::AgentResult;
use crate::runners::spawn::BoxFuture;
use crate::shared::SHARED;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

pub type OnCall = Arc<dyn Fn(String, Value, String) -> BoxFuture<AgentResult> + Send + Sync>;

struct LinkRequest {
    token: String,
    id: String,
    tool: String,
    args: Value,
    client: String,
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Mirrors the strict Zod schema of a link request.
fn parse_line(line: &str) -> Option<LinkRequest> {
    let value: Value = serde_json::from_str(line).ok()?;
    let object = value.as_object()?;
    if object.keys().any(|key| !["token", "id", "tool", "args", "client"].contains(&key.as_str())) {
        return None;
    }
    let text = |key: &str| object.get(key)?.as_str().map(String::from);
    let request = LinkRequest {
        token: text("token")?,
        id: text("id")?,
        tool: text("tool")?,
        args: object.get("args").cloned().unwrap_or(Value::Null),
        client: text("client")?,
    };
    let known_tool = SHARED.tools.iter().any(|tool| tool.name == request.tool);
    let id_ok = (1..=64).contains(&utf16_len(&request.id));
    (known_tool && id_ok && utf16_len(&request.client) <= 100).then_some(request)
}

/// Compares in constant time, so the token can't be guessed byte by byte.
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn answer(id: &str, result: &AgentResult) -> Vec<u8> {
    let mut message = json!({ "id": id });
    if let (Some(target), Value::Object(fields)) = (message.as_object_mut(), result.to_json()) {
        target.extend(fields);
    }
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    line
}

/// Serves one connection until it closes; answers may come back in any order.
pub async fn serve_connection<S>(stream: S, token: Arc<String>, on_call: OnCall)
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (read, mut write) = tokio::io::split(stream);
    let (answers, mut queue) = mpsc::unbounded_channel::<Vec<u8>>();
    let writer = tokio::spawn(async move {
        while let Some(line) = queue.recv().await {
            if write.write_all(&line).await.is_err() {
                break;
            }
        }
        let _ = write.shutdown().await;
    });
    let mut reader = BufReader::new(read);
    let mut line = Vec::new();
    loop {
        line.clear();
        let mut limited = (&mut reader).take(MAX_LINE_BYTES as u64 + 1);
        match limited.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) if line.len() > MAX_LINE_BYTES => break,
            Ok(_) => {}
        }
        let Some(request) =
            std::str::from_utf8(&line).ok().and_then(|text| parse_line(text.trim_end_matches(['\n', '\r'])))
        else {
            let _ = answers.send(answer("", &AgentResult::Err("Malformed request.".into())));
            continue;
        };
        if !same_token(&request.token, &token) {
            let _ = answers
                .send(answer(&request.id, &AgentResult::Err("Wrong token. Restart the agent's MCP server.".into())));
            break;
        }
        let (answers, on_call) = (answers.clone(), on_call.clone());
        tokio::spawn(async move {
            let result = on_call(request.tool, request.args, request.client).await;
            let _ = answers.send(answer(&request.id, &result));
        });
    }
    drop(answers);
    let _ = writer.await;
}

/// A running link server; `close` stops it and removes its files if they are still its own.
pub struct LinkServer {
    paths: LinkPaths,
    token: Arc<String>,
    stop: CancellationToken,
}

impl LinkServer {
    pub async fn close(self) {
        self.stop.cancel();
        let current = tokio::fs::read_to_string(&self.paths.token).await.unwrap_or_default();
        if current != *self.token {
            // A newer host took over these paths; they are its files now.
            return;
        }
        let _ = tokio::fs::remove_file(&self.paths.token).await;
        if cfg!(unix) {
            let _ = tokio::fs::remove_file(&self.paths.socket).await;
        }
    }
}

/// Listens on the user-only socket and writes a fresh token (mode 0600). A previous host's
/// socket is replaced: the newest Chrome connection wins.
pub async fn start_link_server(paths: &LinkPaths, on_call: OnCall) -> std::io::Result<LinkServer> {
    let token = Arc::new(crate::fsutil::random_hex(32));
    std::fs::create_dir_all(&paths.dir)?;
    crate::fsutil::set_mode(&paths.dir, 0o700)?;
    let stop = CancellationToken::new();
    listen(paths, token.clone(), on_call, stop.clone())?;
    crate::fsutil::write_private(&paths.token, &token)?;
    Ok(LinkServer { paths: paths.clone(), token, stop })
}

#[cfg(unix)]
fn listen(paths: &LinkPaths, token: Arc<String>, on_call: OnCall, stop: CancellationToken) -> std::io::Result<()> {
    let _ = std::fs::remove_file(&paths.socket);
    let listener = tokio::net::UnixListener::bind(&paths.socket)?;
    crate::fsutil::set_mode(std::path::Path::new(&paths.socket), 0o600)?;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = stop.cancelled() => break,
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => { tokio::spawn(serve_connection(stream, token.clone(), on_call.clone())); }
                    Err(_) => break,
                },
            }
        }
    });
    Ok(())
}

#[cfg(windows)]
fn listen(paths: &LinkPaths, token: Arc<String>, on_call: OnCall, stop: CancellationToken) -> std::io::Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = paths.socket.clone();
    let mut server = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&name)?;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = stop.cancelled() => break,
                connected = server.connect() => {
                    if connected.is_err() { break; }
                    let Ok(next) = ServerOptions::new().reject_remote_clients(true).create(&name) else { break };
                    let client = std::mem::replace(&mut server, next);
                    tokio::spawn(serve_connection(client, token.clone(), on_call.clone()));
                }
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_strict_well_formed_requests() {
        let ok = r#"{"token":"t","id":"1","tool":"list_mods","args":{},"client":"Codex"}"#;
        assert!(parse_line(ok).is_some());
        for bad in [
            r#"{"token":"t","id":"1","tool":"rm_rf","args":{},"client":"x"}"#,
            r#"{"token":"t","id":"","tool":"list_mods","args":{},"client":"x"}"#,
            r#"{"token":"t","id":"1","tool":"list_mods","args":{},"client":"x","extra":1}"#,
            r#"{"id":"1","tool":"list_mods","args":{},"client":"x"}"#,
            "not json",
        ] {
            assert!(parse_line(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn compares_tokens_exactly() {
        assert!(same_token("abc", "abc"));
        assert!(!same_token("abc", "abd"));
        assert!(!same_token("abc", "abcd"));
    }

    #[test]
    fn answers_carry_the_request_id_and_the_result() {
        let line = answer("7", &AgentResult::Ok(json!({ "n": 1 })));
        let value: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(value, json!({ "id": "7", "ok": true, "value": { "n": 1 } }));
    }
}
