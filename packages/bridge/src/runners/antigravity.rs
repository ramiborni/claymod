//! Antigravity CLI in headless mode (`agy -p`), documented at
//! https://antigravity.google/docs/cli/headless/. Plain stdin isn't a documented prompt source,
//! so the prompt is an argument (the host refuses prompts too long for the OS). API-key mode
//! runs with an empty HOME holding only {"modelProvider":"gemini"}, so no cached Google sign-in
//! is used, and passes GEMINI_API_KEY.

use super::errors::{failure, parse_json_object, run_failure};
use super::prompt::full_prompt_text;
use super::{
    AgentOutput, GenerateResult, Invocation, Parsed, RunContext, RunInput, Runner, cli_schema, model_args, path_string,
};
use crate::protocol::{AgentId, Auth, BridgeError, ErrorKind};
use serde_json::Value;

const SIGN_IN_HINT: &str = "Run 'agy' once in a terminal and sign in, then try again.";
const SCHEMA: &str = "schema.json";
/// agy exits with 3 when --print-timeout runs out.
const TIMEOUT_EXIT_CODE: i32 = 3;

pub static RUNNER: Runner = Runner {
    id: AgentId::Antigravity,
    command: "agy",
    key_env: "GEMINI_API_KEY",
    sign_in_check: None,
    sign_in_hint: SIGN_IN_HINT,
    invocation,
    parse,
};

fn invocation(input: &RunInput, context: &RunContext) -> Invocation {
    let mut invocation = Invocation::default();
    if let Some(schema) = &input.response_schema {
        invocation.files.insert(SCHEMA.into(), cli_schema(schema));
    }
    if input.auth == Auth::ApiKey {
        invocation
            .files
            .insert("home/.gemini/antigravity-cli/settings.json".into(), r#"{"modelProvider":"gemini"}"#.into());
    }
    let seconds = (input.timeout_ms / 1000).saturating_sub(5).max(1);
    let mut args: Vec<String> = vec![
        "-p".into(),
        full_prompt_text(&input.prompt),
        "--output-format".into(),
        "json".into(),
        "--sandbox".into(),
        "--print-timeout".into(),
        format!("{seconds}s"),
    ];
    if input.response_schema.is_some() {
        args.extend(["--json-schema".into(), path_string(&context.work_dir.join(SCHEMA))]);
    }
    args.extend(model_args(input));
    invocation.args = args;
    invocation
}

fn parse(output: &AgentOutput, input: &RunInput) -> Parsed {
    let id = AgentId::Antigravity;
    if output.exit_code == TIMEOUT_EXIT_CODE {
        return Err(BridgeError::new(
            ErrorKind::Timeout,
            "Antigravity CLI ran out of time. Try again, or ask for a smaller change.",
        ));
    }
    let result = parse_json_object(&output.stdout);
    let success = result.as_ref().and_then(|r| r.get("status")).and_then(Value::as_str) == Some("SUCCESS");
    let Some(result) = result.filter(|_| success && output.exit_code == 0) else {
        let error = result_error(&output.stdout);
        let detail = [error.as_str(), &output.stderr, &output.stdout].into_iter().find(|t| !t.is_empty());
        return Err(run_failure(id, input.auth, SIGN_IN_HINT, detail.unwrap_or_default(), output.exit_code));
    };
    let answer = match result.get("structured_output") {
        Some(structured) => structured.to_string(),
        None => result.get("response").and_then(Value::as_str).unwrap_or_default().to_string(),
    };
    if answer.is_empty() {
        return Err(failure(id, "it returned an empty answer", None));
    }
    Ok(GenerateResult { text: answer, model: input.model.clone().unwrap_or_else(|| "antigravity".into()) })
}

fn result_error(stdout: &str) -> String {
    parse_json_object(stdout).and_then(|r| r.get("error").and_then(Value::as_str).map(String::from)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::test_support::{context, input, output};
    use serde_json::json;

    #[test]
    fn leaves_out_the_meta_schema_url_in_the_schema_file() {
        let mut run = input();
        let mut schema = crate::runners::test_support::schema();
        schema.insert("$schema".into(), json!("https://json-schema.org/draft/2020-12/schema"));
        run.response_schema = Some(schema);
        let written: Value = serde_json::from_str(&invocation(&run, &context()).files["schema.json"]).unwrap();
        assert!(written.get("$schema").is_none());
    }

    #[test]
    fn passes_the_prompt_as_p_with_a_schema_file_sandboxed_under_the_timeout() {
        let invocation = invocation(&input(), &context());
        assert_eq!(invocation.args[0], "-p");
        assert!(invocation.args[1].contains("SYSTEM"));
        let schema = crate::runners::path_string(&context().work_dir.join("schema.json"));
        for expected in ["--sandbox", "55s", schema.as_str()] {
            assert!(invocation.args.contains(&expected.to_string()), "{expected}");
        }
    }

    #[test]
    fn api_key_mode_writes_only_model_provider_into_the_empty_home() {
        let mut run = input();
        run.auth = Auth::ApiKey;
        let invocation = invocation(&run, &context());
        assert_eq!(invocation.files["home/.gemini/antigravity-cli/settings.json"], r#"{"modelProvider":"gemini"}"#);
    }

    #[test]
    fn reads_structured_output_on_success() {
        let stdout = json!({ "status": "SUCCESS", "response": "", "structured_output": { "a": 1 } }).to_string();
        assert_eq!(
            parse(&output(&stdout), &input()),
            Ok(GenerateResult { text: r#"{"a":1}"#.into(), model: "antigravity".into() })
        );
    }

    #[test]
    fn maps_exit_code_3_to_a_timeout_and_missing_auth_to_a_sign_in_hint() {
        let timed_out = parse(&AgentOutput { exit_code: 3, ..Default::default() }, &input()).unwrap_err();
        assert_eq!(timed_out.kind, ErrorKind::Timeout);
        let stdout = json!({ "status": "ERROR", "error": "authentication required" }).to_string();
        let failed = parse(&AgentOutput { exit_code: 1, ..output(&stdout) }, &input()).unwrap_err();
        assert!(failed.message.contains("Run 'agy' once"));
    }
}
