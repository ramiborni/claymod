//! The `claymod-bridge mcp` side of the local link: sends one tool call and waits for its answer.

use super::paths::LinkPaths;
use crate::protocol::AgentResult;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

pub const NOT_LISTENING: &str = "Claymod isn't accepting agents right now. In Chrome, open Claymod settings and turn on “Let agents use Claymod (MCP)”, then keep Chrome open.";

pub struct Call {
    pub tool: String,
    pub args: Value,
    pub client: String,
}

pub async fn call_link(paths: &LinkPaths, call: Call, timeout: Duration) -> AgentResult {
    let Ok(token) = tokio::fs::read_to_string(&paths.token).await else {
        return AgentResult::Err(NOT_LISTENING.into());
    };
    let id = crate::fsutil::random_hex(16);
    let request =
        json!({ "token": token.trim(), "id": id, "tool": call.tool, "args": call.args, "client": call.client });
    let exchange = async {
        match connect(&paths.socket).await {
            Ok(stream) => exchange(stream, &request, &id).await,
            Err(_) => AgentResult::Err(NOT_LISTENING.into()),
        }
    };
    tokio::time::timeout(timeout, exchange)
        .await
        .unwrap_or_else(|_| AgentResult::Err("Claymod didn't answer in time. Try again.".into()))
}

async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(stream: S, request: &Value, id: &str) -> AgentResult {
    let (read, mut write) = tokio::io::split(stream);
    let mut line = request.to_string();
    line.push('\n');
    if write.write_all(line.as_bytes()).await.is_err() {
        return AgentResult::Err(NOT_LISTENING.into());
    }
    let mut answer = String::new();
    match BufReader::new(read).read_line(&mut answer).await {
        Ok(0) | Err(_) => return AgentResult::Err(NOT_LISTENING.into()),
        Ok(_) => {}
    }
    let Ok(message) = serde_json::from_str::<Value>(&answer) else {
        return AgentResult::Err("Claymod sent an unreadable answer.".into());
    };
    if message.get("id").and_then(Value::as_str) != Some(id) {
        return AgentResult::Err("Claymod sent an unexpected answer.".into());
    }
    let mut result = message;
    if let Some(object) = result.as_object_mut() {
        object.remove("id");
    }
    AgentResult::from_json(&result).unwrap_or_else(|| AgentResult::Err("Claymod sent an unreadable answer.".into()))
}

#[cfg(unix)]
async fn connect(socket: &str) -> std::io::Result<tokio::net::UnixStream> {
    tokio::net::UnixStream::connect(socket).await
}

#[cfg(windows)]
async fn connect(socket: &str) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(socket)
}
