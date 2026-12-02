//! Messages between the extension and claymod-bridge over Chrome native messaging. The schema
//! lives in packages/core (bridgeRequestSchema); `parse_request` re-implements its rules and is
//! tested against the sample verdicts in shared/protocol.json.

use crate::shared::SHARED;
use serde::Serialize;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AgentId {
    ClaudeCode,
    Codex,
    Gemini,
    Antigravity,
}

impl AgentId {
    pub const ALL: [AgentId; 4] = [Self::ClaudeCode, Self::Codex, Self::Gemini, Self::Antigravity];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Gemini => "gemini",
            Self::Antigravity => "antigravity",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == value)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Gemini => "Gemini CLI",
            Self::Antigravity => "Antigravity CLI",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    Cli,
    ApiKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub system: String,
    pub messages: Vec<Message>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Generate {
    pub id: String,
    pub agent: AgentId,
    pub auth: Auth,
    pub model: Option<String>,
    pub prompt: Prompt,
    pub response_schema: Option<Map<String, Value>>,
    pub timeout_ms: Option<u64>,
}

/// An agent tool call's answer from the extension.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentResult {
    Ok(Value),
    Err(String),
}

impl AgentResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok(value) => json!({ "ok": true, "value": value }),
            Self::Err(error) => json!({ "ok": false, "error": error }),
        }
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        match object.get("ok")? {
            Value::Bool(true) if keys_within(object, &["ok", "value"]) => Some(Self::Ok(object.get("value")?.clone())),
            Value::Bool(false) if keys_within(object, &["ok", "error"]) => {
                Some(Self::Err(object.get("error")?.as_str()?.to_string()))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Hello { id: String },
    Generate(Box<Generate>),
    Cancel { id: String, target: String },
    SetKey { id: String, agent: AgentId, key: String },
    DeleteKey { id: String, agent: AgentId },
    Serve { id: String },
    AgentResult { id: String, call_id: String, result: AgentResult },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorKind {
    BadRequest,
    AgentNotFound,
    Auth,
    Timeout,
    Cancelled,
    AgentFailed,
    TooLarge,
    Keychain,
    Link,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BridgeError {
    pub kind: ErrorKind,
    /// Shown to the user; says what to do next.
    pub message: String,
}

impl BridgeError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}

/// The answer to one request, matched by id.
pub fn ok_response(id: &str, value: Value) -> Value {
    json!({ "id": id, "ok": true, "value": value })
}

pub fn error_response(id: &str, error: &BridgeError) -> Value {
    json!({ "id": id, "ok": false, "error": error })
}

/// The request's id, if it has a readable one, so even a rejected request gets an answer.
pub fn id_of(raw: &Value) -> String {
    raw.get("id").and_then(Value::as_str).map(|id| id.chars().take(64).collect()).unwrap_or_default()
}

fn keys_within(object: &Map<String, Value>, allowed: &[&str]) -> bool {
    object.keys().all(|key| allowed.contains(&key.as_str()))
}

fn request_id(object: &Map<String, Value>, key: &str) -> Option<String> {
    let id = object.get(key)?.as_str()?;
    (1..=64).contains(&id.chars().count()).then(|| id.to_string())
}

fn agent(object: &Map<String, Value>) -> Option<AgentId> {
    AgentId::parse(object.get("agent")?.as_str()?)
}

/// Passed to the agent as a command-line argument, so only plain model-name characters.
pub fn valid_model(model: &str) -> bool {
    let count = model.chars().count();
    (1..=200).contains(&count) && model.chars().all(|c| c.is_ascii_alphanumeric() || "._:/@+-".contains(c))
}

fn prompt(value: &Value) -> Option<Prompt> {
    let object = value.as_object()?;
    if !keys_within(object, &["system", "messages"]) {
        return None;
    }
    let system = object.get("system")?.as_str()?.to_string();
    let raw = object.get("messages")?.as_array()?;
    let mut messages = Vec::with_capacity(raw.len());
    for message in raw {
        let message = message.as_object()?;
        if !keys_within(message, &["role", "content"]) {
            return None;
        }
        let role = match message.get("role")?.as_str()? {
            "user" => Role::User,
            "assistant" => Role::Assistant,
            _ => return None,
        };
        let content = message.get("content")?.as_str()?.to_string();
        messages.push(Message { role, content });
    }
    (!messages.is_empty()).then_some(Prompt { system, messages })
}

fn generate(object: &Map<String, Value>) -> Option<Request> {
    const KEYS: &[&str] = &["type", "id", "agent", "auth", "model", "prompt", "responseSchema", "timeoutMs"];
    if !keys_within(object, KEYS) {
        return None;
    }
    let auth = match object.get("auth")?.as_str()? {
        "cli" => Auth::Cli,
        "api-key" => Auth::ApiKey,
        _ => return None,
    };
    let model = match object.get("model") {
        None => None,
        Some(value) => Some(value.as_str().filter(|m| valid_model(m))?.to_string()),
    };
    let response_schema = match object.get("responseSchema") {
        None => None,
        Some(value) => Some(value.as_object()?.clone()),
    };
    let timeout_ms = match object.get("timeoutMs") {
        None => None,
        Some(value) => {
            let ms = value.as_u64()?;
            (1_000..=SHARED.max_agent_timeout_ms).contains(&ms).then_some(ms)?;
            Some(ms)
        }
    };
    Some(Request::Generate(Box::new(Generate {
        id: request_id(object, "id")?,
        agent: agent(object)?,
        auth,
        model,
        prompt: prompt(object.get("prompt")?)?,
        response_schema,
        timeout_ms,
    })))
}

/// Parses one message from the extension, applying every rule of bridgeRequestSchema.
pub fn parse_request(raw: &Value) -> Option<Request> {
    let object = raw.as_object()?;
    let only = |keys: &[&str]| keys_within(object, keys).then_some(());
    let id = || request_id(object, "id");
    match object.get("type")?.as_str()? {
        "hello" => {
            only(&["type", "id"])?;
            Some(Request::Hello { id: id()? })
        }
        "generate" => generate(object),
        "cancel" => {
            only(&["type", "id", "target"])?;
            Some(Request::Cancel { id: id()?, target: request_id(object, "target")? })
        }
        "setKey" => {
            only(&["type", "id", "agent", "key"])?;
            let key = object.get("key")?.as_str()?;
            (1..=4096).contains(&key.chars().count()).then_some(())?;
            Some(Request::SetKey { id: id()?, agent: agent(object)?, key: key.to_string() })
        }
        "deleteKey" => {
            only(&["type", "id", "agent"])?;
            Some(Request::DeleteKey { id: id()?, agent: agent(object)? })
        }
        "serve" => {
            only(&["type", "id"])?;
            Some(Request::Serve { id: id()? })
        }
        "agentResult" => {
            only(&["type", "id", "callId", "result"])?;
            Some(Request::AgentResult {
                id: id()?,
                call_id: request_id(object, "callId")?,
                result: AgentResult::from_json(object.get("result")?)?,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_zod_on_every_sample() {
        for sample in &SHARED.samples {
            assert_eq!(
                parse_request(&sample.message).is_some(),
                sample.valid,
                "Zod says valid={} for {}",
                sample.valid,
                sample.message
            );
        }
    }

    #[test]
    fn agent_ids_labels_and_commands_match_core() {
        let ours: Vec<_> =
            AgentId::ALL.iter().map(|id| (id.as_str(), id.label(), crate::runners::runner(*id).command)).collect();
        let core: Vec<_> =
            SHARED.agents.iter().map(|a| (a.id.as_str(), a.label.as_str(), a.command.as_str())).collect();
        assert_eq!(ours, core);
    }

    #[test]
    fn error_kinds_serialize_like_core() {
        let kinds = [
            ErrorKind::BadRequest,
            ErrorKind::AgentNotFound,
            ErrorKind::Auth,
            ErrorKind::Timeout,
            ErrorKind::Cancelled,
            ErrorKind::AgentFailed,
            ErrorKind::TooLarge,
            ErrorKind::Keychain,
            ErrorKind::Link,
        ];
        let ours: Vec<Value> = kinds.iter().map(|k| serde_json::to_value(k).unwrap()).collect();
        let core: Value = serde_json::from_str(include_str!("../shared/protocol.json")).unwrap();
        assert_eq!(Value::Array(ours), core["errorKinds"]);
    }
}
