//! Gemini CLI in headless mode, documented at https://geminicli.com/docs/cli/headless/.
//! The prompt goes on stdin and -p appends the final instruction. It has no schema flag, so
//! Claymod's own validation (and one retry) does all the checking. API-key mode runs with an
//! empty HOME so no cached Google sign-in is used, and passes GEMINI_API_KEY.

use super::errors::{failure, first_key, parse_json_object, run_failure};
use super::prompt::full_prompt_text;
use super::{AgentOutput, GenerateResult, Invocation, Parsed, RunContext, RunInput, Runner, model_args};
use crate::protocol::AgentId;
use serde_json::Value;

const SIGN_IN_HINT: &str = "Run 'gemini' once in a terminal and sign in, then try again.";
const FINAL_INSTRUCTION: &str = "Answer with the JSON object only, as the instructions above describe.";

pub static RUNNER: Runner = Runner {
    id: AgentId::Gemini,
    command: "gemini",
    key_env: "GEMINI_API_KEY",
    sign_in_check: None,
    sign_in_hint: SIGN_IN_HINT,
    invocation,
    parse,
};

fn invocation(input: &RunInput, _context: &RunContext) -> Invocation {
    let mut args: Vec<String> =
        ["-p", FINAL_INSTRUCTION, "--output-format", "json", "--approval-mode", "default"].map(String::from).into();
    args.extend(model_args(input));
    Invocation { args, stdin: full_prompt_text(&input.prompt), ..Default::default() }
}

fn error_text(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Object(object)) if object.contains_key("message") => match &object["message"] {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        },
        Some(other) => other.to_string(),
    }
}

fn parse(output: &AgentOutput, input: &RunInput) -> Parsed {
    let id = AgentId::Gemini;
    let result = parse_json_object(&output.stdout);
    let problem = result.as_ref().map(|r| error_text(r.get("error"))).unwrap_or_default();
    let Some(result) = result.filter(|_| problem.is_empty() && output.exit_code == 0) else {
        let fallback = if output.stderr.is_empty() { &output.stdout } else { &output.stderr };
        let detail = if problem.is_empty() { fallback } else { &problem };
        return Err(run_failure(id, input.auth, SIGN_IN_HINT, detail, output.exit_code));
    };
    let answer = result.get("response").and_then(Value::as_str).unwrap_or_default();
    if answer.is_empty() {
        return Err(failure(id, "it returned an empty answer", None));
    }
    let model = first_key(result.get("stats").and_then(|stats| stats.get("models")))
        .or_else(|| input.model.clone())
        .unwrap_or_else(|| "gemini".into());
    Ok(GenerateResult { text: answer.into(), model })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::test_support::{context, input, output};
    use serde_json::json;

    #[test]
    fn sends_the_prompt_on_stdin_with_p_as_the_final_instruction() {
        let mut run = input();
        run.model = Some("flash".into());
        let invocation = invocation(&run, &context());
        assert_eq!(invocation.args[0], "-p");
        assert!(invocation.args.contains(&"--output-format".to_string()));
        assert_eq!(invocation.args[invocation.args.len() - 2..], ["--model".to_string(), "flash".to_string()]);
        assert!(invocation.stdin.contains("SYSTEM"));
    }

    #[test]
    fn reads_response_and_the_model_from_stats() {
        let stdout = json!({ "response": "{}", "stats": { "models": { "gemini-3-pro": {} } } }).to_string();
        assert_eq!(
            parse(&output(&stdout), &input()),
            Ok(GenerateResult { text: "{}".into(), model: "gemini-3-pro".into() })
        );
    }

    #[test]
    fn reports_the_error_object() {
        let stdout = json!({ "error": { "message": "Quota exceeded" } }).to_string();
        let failed = parse(&AgentOutput { exit_code: 1, ..output(&stdout) }, &input()).unwrap_err();
        assert!(failed.message.contains("Quota exceeded"));
    }
}
