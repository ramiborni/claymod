//! One runner per agent CLI: how to start it (pure data) and how to read its answer.

mod antigravity;
mod claude_code;
mod codex;
pub mod command_line;
pub mod errors;
mod gemini;
pub mod locate;
pub mod prompt;
pub mod run_agent;
pub mod spawn;
pub mod strict_schema;

use crate::env::Env;
use crate::protocol::{AgentId, Auth, BridgeError, Prompt};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct RunInput {
    pub prompt: Prompt,
    pub response_schema: Option<Map<String, Value>>,
    pub model: Option<String>,
    pub auth: Auth,
    pub timeout_ms: u64,
}

/// Where a run happens. Every run gets a fresh, empty temporary folder.
pub struct RunContext<'a> {
    pub work_dir: &'a Path,
    /// Used as HOME in API-key mode, so the CLI never sees the user's sign-in.
    pub home_dir: &'a Path,
}

/// How to start the agent. Pure data, so runners are unit-tested without spawning anything.
#[derive(Debug, Default)]
pub struct Invocation {
    pub args: Vec<String>,
    pub stdin: String,
    /// Extra environment variables for this agent, on top of the base environment.
    pub env: Env,
    /// Files written before the run, keyed by path relative to the working directory.
    pub files: BTreeMap<String, String>,
    /// A file the agent writes its answer to, relative to the working directory.
    pub output_file: Option<&'static str>,
}

#[derive(Debug, Default)]
pub struct AgentOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    /// Contents of Invocation::output_file, when the agent wrote it.
    pub output_file: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GenerateResult {
    pub text: String,
    pub model: String,
}

pub type Parsed = Result<GenerateResult, BridgeError>;

pub struct Runner {
    pub id: AgentId,
    /// Executable name looked up on PATH.
    pub command: &'static str,
    /// Environment variable that carries an API key in API-key mode.
    pub key_env: &'static str,
    /// Arguments of a quick, offline sign-in check, when the CLI documents one.
    pub sign_in_check: Option<&'static [&'static str]>,
    /// What to do when the CLI's own sign-in is missing.
    pub sign_in_hint: &'static str,
    pub invocation: fn(&RunInput, &RunContext) -> Invocation,
    pub parse: fn(&AgentOutput, &RunInput) -> Parsed,
}

/// The one place runners are registered. Add a new agent here and in AGENT_IDS (core).
pub fn runner(id: AgentId) -> &'static Runner {
    match id {
        AgentId::ClaudeCode => &claude_code::RUNNER,
        AgentId::Codex => &codex::RUNNER,
        AgentId::Gemini => &gemini::RUNNER,
        AgentId::Antigravity => &antigravity::RUNNER,
    }
}

/// The response schema as JSON for a CLI flag or file, without the `$schema` meta-schema URL:
/// it changes nothing about validation, and Claude Code rejects the draft 2020-12 one.
pub fn cli_schema(schema: &Map<String, Value>) -> String {
    let mut schema = schema.clone();
    schema.remove("$schema");
    Value::Object(schema).to_string()
}

pub fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn model_args(input: &RunInput) -> Vec<String> {
    input.model.iter().flat_map(|model| ["--model".to_string(), model.clone()]).collect()
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::protocol::{Message, Role};
    use serde_json::json;

    pub fn schema() -> Map<String, Value> {
        json!({ "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] })
            .as_object()
            .cloned()
            .unwrap()
    }

    pub fn input() -> RunInput {
        RunInput {
            prompt: Prompt {
                system: "SYSTEM".into(),
                messages: vec![Message { role: Role::User, content: "USER".into() }],
            },
            response_schema: Some(schema()),
            model: None,
            auth: Auth::Cli,
            timeout_ms: 60_000,
        }
    }

    pub fn context() -> RunContext<'static> {
        RunContext { work_dir: Path::new("/tmp/w"), home_dir: Path::new("/tmp/w/home") }
    }

    pub fn output(stdout: &str) -> AgentOutput {
        AgentOutput { stdout: stdout.into(), ..Default::default() }
    }
}
