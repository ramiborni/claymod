//! Claude Code in headless mode (`claude -p`), documented at
//! https://code.claude.com/docs/en/headless. No tools, no MCP servers, no saved session.
//! CLI mode keeps the user's own sign-in and user settings (Anthropic's terms allow an
//! unmodified Claude Code signed in by the user). API-key mode adds --bare, which reads
//! ANTHROPIC_API_KEY only and never OAuth or the keychain.

use super::errors::{failure, first_key, parse_json_object, run_failure};
use super::prompt::conversation_text;
use super::{AgentOutput, GenerateResult, Invocation, Parsed, RunContext, RunInput, Runner, cli_schema, model_args};
use crate::protocol::{AgentId, Auth};
use serde_json::Value;

const SIGN_IN_HINT: &str = "Run 'claude' once in a terminal and sign in, then try again.";

pub static RUNNER: Runner = Runner {
    id: AgentId::ClaudeCode,
    command: "claude",
    key_env: "ANTHROPIC_API_KEY",
    sign_in_check: Some(&["auth", "status"]),
    sign_in_hint: SIGN_IN_HINT,
    invocation,
    parse,
};

fn invocation(input: &RunInput, _context: &RunContext) -> Invocation {
    let mut args: Vec<String> = [
        "-p",
        "--output-format",
        "json",
        "--system-prompt-file",
        "system-prompt.md",
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--disable-slash-commands",
    ]
    .map(String::from)
    .into();
    match input.auth {
        Auth::ApiKey => args.push("--bare".into()),
        Auth::Cli => args.extend(["--setting-sources".into(), "user".into()]),
    }
    if let Some(schema) = &input.response_schema {
        args.extend(["--json-schema".into(), cli_schema(schema)]);
    }
    args.extend(model_args(input));
    Invocation {
        args,
        stdin: conversation_text(&input.prompt.messages),
        files: [("system-prompt.md".to_string(), input.prompt.system.clone())].into(),
        ..Default::default()
    }
}

fn parse(output: &AgentOutput, input: &RunInput) -> Parsed {
    let id = AgentId::ClaudeCode;
    let Some(result) = parse_json_object(&output.stdout) else {
        let detail = if output.stderr.is_empty() { &output.stdout } else { &output.stderr };
        return Err(run_failure(id, input.auth, SIGN_IN_HINT, detail, output.exit_code));
    };
    let text = result.get("result").and_then(Value::as_str).unwrap_or_default();
    if result.get("is_error") == Some(&Value::Bool(true)) || output.exit_code != 0 {
        let detail = if text.is_empty() { &output.stderr } else { text };
        return Err(run_failure(id, input.auth, SIGN_IN_HINT, detail, output.exit_code));
    }
    let answer = match result.get("structured_output") {
        Some(structured) => structured.to_string(),
        None => text.to_string(),
    };
    if answer.is_empty() {
        return Err(failure(id, "it returned an empty answer", None));
    }
    let model =
        first_key(result.get("modelUsage")).or_else(|| input.model.clone()).unwrap_or_else(|| "claude-code".into());
    Ok(GenerateResult { text: answer, model })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ErrorKind;
    use crate::runners::test_support::{context, input, output, schema};
    use serde_json::json;

    #[test]
    fn runs_headless_with_no_tools_no_mcp_and_no_saved_session() {
        let mut run = input();
        run.model = Some("opus".into());
        let invocation = invocation(&run, &context());
        let expected: Vec<String> = [
            "-p",
            "--output-format",
            "json",
            "--system-prompt-file",
            "system-prompt.md",
            "--tools",
            "",
            "--strict-mcp-config",
            "--no-session-persistence",
            "--disable-slash-commands",
            "--setting-sources",
            "user",
            "--json-schema",
            &Value::Object(schema()).to_string(),
            "--model",
            "opus",
        ]
        .map(String::from)
        .into();
        assert_eq!(invocation.args, expected);
        assert_eq!(invocation.files, [("system-prompt.md".to_string(), "SYSTEM".to_string())].into());
        assert_eq!(invocation.stdin, "USER");
    }

    #[test]
    fn leaves_out_the_meta_schema_url_that_claude_code_rejects() {
        // Claude Code 2.1.327 fails with "no schema with key or ref" on a draft 2020-12 $schema.
        let mut run = input();
        let mut schema = schema();
        schema.insert("$schema".into(), json!("https://json-schema.org/draft/2020-12/schema"));
        run.response_schema = Some(schema);
        let invocation = invocation(&run, &context());
        let at = invocation.args.iter().position(|a| a == "--json-schema").unwrap();
        let passed: Value = serde_json::from_str(&invocation.args[at + 1]).unwrap();
        assert!(passed.get("$schema").is_none());
        assert_eq!(passed["type"], "object");
    }

    #[test]
    fn api_key_mode_uses_bare() {
        let mut run = input();
        run.auth = Auth::ApiKey;
        let args = invocation(&run, &context()).args;
        assert!(args.contains(&"--bare".to_string()));
        assert!(!args.contains(&"--setting-sources".to_string()));
    }

    #[test]
    fn reads_structured_output_and_the_model_from_model_usage() {
        let stdout = json!({
            "is_error": false,
            "result": "{\"name\":\"x\"}",
            "structured_output": { "name": "x" },
            "modelUsage": { "claude-haiku-5-5": {} }
        });
        assert_eq!(
            parse(&output(&stdout.to_string()), &input()),
            Ok(GenerateResult { text: r#"{"name":"x"}"#.into(), model: "claude-haiku-5-5".into() })
        );
    }

    #[test]
    fn falls_back_to_the_result_text() {
        let mut run = input();
        run.model = Some("sonnet".into());
        let stdout = json!({ "is_error": false, "result": "{}" }).to_string();
        assert_eq!(parse(&output(&stdout), &run), Ok(GenerateResult { text: "{}".into(), model: "sonnet".into() }));
    }

    #[test]
    fn explains_a_missing_sign_in() {
        let stdout = json!({ "is_error": true, "result": "Not logged in · Please run /login" }).to_string();
        let failed = parse(&AgentOutput { exit_code: 1, ..output(&stdout) }, &input()).unwrap_err();
        assert_eq!(failed.kind, ErrorKind::Auth);
        assert!(failed.message.contains("Run 'claude' once"));
    }

    #[test]
    fn an_api_key_auth_failure_points_at_the_saved_key() {
        let mut run = input();
        run.auth = Auth::ApiKey;
        let stdout = json!({ "is_error": true, "result": "Invalid API key" }).to_string();
        let failed = parse(&AgentOutput { exit_code: 1, ..output(&stdout) }, &run).unwrap_err();
        assert!(failed.message.contains("claymod-bridge keys set claude-code"));
    }

    #[test]
    fn reports_other_failures_with_the_clis_own_words() {
        let out = AgentOutput { exit_code: 2, stderr: "boom\nreal reason".into(), ..Default::default() };
        let failed = parse(&out, &input()).unwrap_err();
        assert_eq!(failed.kind, ErrorKind::AgentFailed);
        assert!(failed.message.contains("real reason"));
    }
}
