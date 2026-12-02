//! Answers one request from the extension. Generate calls run side by side and can be cancelled.

use super::agent_link::AgentLink;
use crate::keys::KEYCHAIN_HELP;
use crate::protocol::{AgentId, BridgeError, ErrorKind, Request, error_response, id_of, ok_response, parse_request};
use crate::runners::run_agent::{AgentDeps, agent_search_path, run_agent};
use crate::runners::{RunInput, runner};
use crate::shared::SHARED;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

pub struct Dispatcher {
    pub agents: AgentDeps,
    pub version: String,
    /// The local socket agents reach through `claymod-bridge mcp`.
    pub link: Option<Arc<AgentLink>>,
    in_flight: Mutex<HashMap<String, CancellationToken>>,
}

fn bad_request() -> BridgeError {
    BridgeError::new(
        ErrorKind::BadRequest,
        "The bridge didn't understand Claymod's request. Update claymod-bridge and the extension to their latest versions.",
    )
}

impl Dispatcher {
    pub fn new(agents: AgentDeps, version: String, link: Option<Arc<AgentLink>>) -> Self {
        Self { agents, version, link, in_flight: Mutex::new(HashMap::new()) }
    }

    fn in_flight(&self) -> std::sync::MutexGuard<'_, HashMap<String, CancellationToken>> {
        self.in_flight.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    async fn hello(&self) -> Value {
        let path = agent_search_path(&self.agents.machine, self.agents.saved_path.as_deref());
        let keys = self.agents.keys.clone();
        let stored = tokio::task::spawn_blocking(move || {
            let keychain = keys.available();
            let stored: Vec<bool> =
                AgentId::ALL.iter().map(|id| keychain && keys.get(*id).ok().flatten().is_some()).collect();
            (keychain, stored)
        })
        .await
        .unwrap_or((false, vec![false; AgentId::ALL.len()]));
        let agents: Vec<Value> = AgentId::ALL
            .iter()
            .zip(stored.1)
            .map(|(id, key_stored)| {
                let found = (self.agents.which)(runner(*id).command, &path);
                let mut status = Map::new();
                status.insert("id".into(), json!(id.as_str()));
                status.insert("found".into(), json!(found.is_some()));
                if let Some(path) = found {
                    status.insert("path".into(), json!(path));
                }
                status.insert("keyStored".into(), json!(key_stored));
                Value::Object(status)
            })
            .collect();
        json!({
            "bridgeVersion": self.version,
            "protocolVersion": SHARED.protocol_version,
            "agents": agents,
            "keychain": stored.0,
        })
    }

    async fn key_change(
        &self,
        id: &str,
        change: impl FnOnce(&dyn crate::keys::KeyStore) -> bool + Send + 'static,
    ) -> Value {
        let keys = self.agents.keys.clone();
        let changed = tokio::task::spawn_blocking(move || change(keys.as_ref())).await.unwrap_or(false);
        if changed {
            ok_response(id, Value::Null)
        } else {
            error_response(id, &BridgeError::new(ErrorKind::Keychain, KEYCHAIN_HELP))
        }
    }

    /// `shutdown` fires when Chrome closes the port; running agents stop with it.
    pub async fn dispatch(&self, raw: Value, shutdown: &CancellationToken) -> Value {
        let Some(request) = parse_request(&raw) else {
            return error_response(&id_of(&raw), &bad_request());
        };
        match request {
            Request::Hello { id } => ok_response(&id, self.hello().await),
            Request::Generate(generate) => {
                let cancel = shutdown.child_token();
                self.in_flight().insert(generate.id.clone(), cancel.clone());
                let input = RunInput {
                    prompt: generate.prompt,
                    response_schema: generate.response_schema,
                    model: generate.model,
                    auth: generate.auth,
                    timeout_ms: generate.timeout_ms.unwrap_or(SHARED.default_agent_timeout_ms),
                };
                let result = run_agent(runner(generate.agent), &input, &self.agents, &cancel).await;
                self.in_flight().remove(&generate.id);
                match result {
                    Ok(value) => ok_response(&generate.id, json!(value)),
                    Err(error) => error_response(&generate.id, &error),
                }
            }
            Request::Cancel { id, target } => {
                if let Some(token) = self.in_flight().get(&target) {
                    token.cancel();
                }
                ok_response(&id, Value::Null)
            }
            Request::SetKey { id, agent, key } => self.key_change(&id, move |keys| keys.set(agent, &key).is_ok()).await,
            Request::DeleteKey { id, agent } => self.key_change(&id, move |keys| keys.delete(agent).is_ok()).await,
            Request::Serve { id } => match &self.link {
                None => error_response(&id, &bad_request()),
                Some(link) => match link.start().await {
                    Ok(socket) => ok_response(&id, json!({ "socket": socket })),
                    Err(error) => error_response(&id, &error),
                },
            },
            Request::AgentResult { id, call_id, result } => {
                if let Some(link) = &self.link {
                    link.resolve(&call_id, result);
                }
                ok_response(&id, Value::Null)
            }
        }
    }
}
