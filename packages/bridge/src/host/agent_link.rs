//! Turns calls arriving on the local socket into `agentCall` messages to the extension, and the
//! extension's `agentResult` messages back into answers. Lives as long as the native host.

use crate::link::paths::LinkPaths;
use crate::link::server::{LinkServer, OnCall, start_link_server};
use crate::protocol::{AgentResult, BridgeError, ErrorKind};
use crate::shared::SHARED;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

/// Time for the extension to answer one agent call, including the user's approval.
pub fn agent_call_timeout() -> Duration {
    Duration::from_millis(SHARED.agent_approval_timeout_ms + 10_000)
}

/// Sends a message to the extension; false when it couldn't be sent.
pub type PushMessage = Box<dyn Fn(&Value) -> bool + Send + Sync>;

struct Calls {
    pending: Mutex<HashMap<String, oneshot::Sender<AgentResult>>>,
    push: PushMessage,
    timeout: Duration,
}

impl Calls {
    fn pending(&self) -> std::sync::MutexGuard<'_, HashMap<String, oneshot::Sender<AgentResult>>> {
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    async fn call(&self, tool: String, args: Value, client: String) -> AgentResult {
        let call_id = crate::fsutil::random_hex(16);
        let (done, answer) = oneshot::channel();
        self.pending().insert(call_id.clone(), done);
        let message = json!({ "type": "agentCall", "callId": call_id, "tool": tool, "args": args, "client": client });
        if !(self.push)(&message) {
            self.pending().remove(&call_id);
            return AgentResult::Err("This request is too large to send to Claymod.".into());
        }
        let result = tokio::time::timeout(self.timeout, answer).await;
        self.pending().remove(&call_id);
        match result {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => AgentResult::Err("Chrome closed the connection to Claymod.".into()),
            Err(_) => AgentResult::Err("Claymod didn't answer in time. Try again.".into()),
        }
    }
}

pub struct AgentLink {
    paths: LinkPaths,
    calls: Arc<Calls>,
    /// Concurrent "serve" requests wait on this lock, so they never race for the socket.
    server: tokio::sync::Mutex<Option<LinkServer>>,
}

impl AgentLink {
    pub fn new(paths: LinkPaths, push: PushMessage, timeout: Duration) -> Self {
        let calls = Arc::new(Calls { pending: Mutex::new(HashMap::new()), push, timeout });
        Self { paths, calls, server: tokio::sync::Mutex::new(None) }
    }

    pub async fn start(&self) -> Result<String, BridgeError> {
        let mut server = self.server.lock().await;
        if server.is_none() {
            let calls = self.calls.clone();
            let on_call: OnCall = Arc::new(move |tool, args, client| {
                let calls = calls.clone();
                Box::pin(async move { calls.call(tool, args, client).await })
            });
            let started = start_link_server(&self.paths, on_call).await.map_err(|error| {
                BridgeError::new(
                    ErrorKind::Link,
                    format!("claymod-bridge couldn't open its local socket ({error}). Run 'claymod-bridge doctor'."),
                )
            })?;
            *server = Some(started);
        }
        Ok(self.paths.socket.clone())
    }

    pub fn resolve(&self, call_id: &str, result: AgentResult) {
        if let Some(done) = self.calls.pending().remove(call_id) {
            let _ = done.send(result);
        }
    }

    /// Ends every waiting call ("Chrome closed the connection") and stops listening.
    pub async fn close(&self) {
        self.calls.pending().clear();
        if let Some(server) = self.server.lock().await.take() {
            server.close().await;
        }
    }
}
