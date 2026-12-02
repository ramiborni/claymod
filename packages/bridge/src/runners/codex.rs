//! Codex in non-interactive mode (`codex exec`), documented at
//! https://learn.chatgpt.com/docs/non-interactive-mode. Read-only sandbox in an empty folder,
//! nothing saved. API-key mode points CODEX_HOME at an empty folder so a saved login is never
//! used, and passes the key in CODEX_API_KEY.

use super::errors::{failure, run_failure};
use super::prompt::full_prompt_text;
use super::strict_schema::{strip_nulls, to_strict_schema};
use super::{AgentOutput, GenerateResult, Invocation, Parsed, RunContext, RunInput, Runner, model_args, path_string};
use crate::protocol::{AgentId, Auth};
use serde_json::Value;

const SIGN_IN_HINT: &str = "Run 'codex login' in a terminal, then try again.";
const OUTPUT: &str = "answer.txt";
const SCHEMA: &str = "schema.json";

pub static RUNNER: Runner = Runner {
    id: AgentId::Codex,
    command: "codex",
    key_env: "CODEX_API_KEY",
    sign_in_check: Some(&["login", "status"]),
    sign_in_hint: SIGN_IN_HINT,
    invocation,
    parse,
};

fn invocation(input: &RunInput, context: &RunContext) -> Invocation {
    let mut invocation =
        Invocation { stdin: full_prompt_text(&input.prompt), output_file: Some(OUTPUT), ..Default::default() };
    if let Some(schema) = &input.response_schema {
        invocation.files.insert(SCHEMA.into(), Value::Object(to_strict_schema(schema)).to_string());
    }
    if input.auth == Auth::ApiKey {
        invocation.env.insert("CODEX_HOME".into(), path_string(&context.home_dir.join(".codex")));
        invocation.files.insert("home/.codex/config.toml".into(), String::new());
    }
    let work_dir = path_string(context.work_dir);
    let mut args: Vec<String> = [
        "exec",
        "--sandbox",
        "read-only",
        "--ephemeral",
        "--skip-git-repo-check",
        "--color",
        "never",
        "-C",
        &work_dir,
        "--output-last-message",
        &path_string(&context.work_dir.join(OUTPUT)),
    ]
    .map(String::from)
    .into();
    if input.response_schema.is_some() {
        args.extend(["--output-schema".into(), path_string(&context.work_dir.join(SCHEMA))]);
    }
    args.extend(model_args(input));
    args.push("-".into());
    invocation.args = args;
    invocation
}

fn parse(output: &AgentOutput, input: &RunInput) -> Parsed {
    let id = AgentId::Codex;
    if output.exit_code != 0 {
        let detail = if output.stderr.is_empty() { &output.stdout } else { &output.stderr };
        return Err(run_failure(id, input.auth, SIGN_IN_HINT, detail, output.exit_code));
    }
    let answer = output.output_file.as_deref().map(str::trim).unwrap_or_default();
    if answer.is_empty() {
        let detail = if output.stderr.is_empty() { "it returned an empty answer" } else { &output.stderr };
        return Err(failure(id, detail, None));
    }
    let text = if input.response_schema.is_some() { strip_nulls(answer) } else { answer.to_string() };
    Ok(GenerateResult { text, model: input.model.clone().unwrap_or_else(|| "codex".into()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::test_support::{context, input};

    fn work(file: &str) -> String {
        path_string(&context().work_dir.join(file))
    }

    #[test]
    fn runs_exec_read_only_and_ephemeral_in_the_work_dir_prompt_on_stdin() {
        let mut run = input();
        run.model = Some("gpt-6".into());
        let invocation = invocation(&run, &context());
        let expected: Vec<String> = [
            "exec",
            "--sandbox",
            "read-only",
            "--ephemeral",
            "--skip-git-repo-check",
            "--color",
            "never",
            "-C",
            "/tmp/w",
            "--output-last-message",
            &work("answer.txt"),
            "--output-schema",
            &work("schema.json"),
            "--model",
            "gpt-6",
            "-",
        ]
        .map(String::from)
        .into();
        assert_eq!(invocation.args, expected);
        assert!(invocation.stdin.contains("SYSTEM") && invocation.stdin.contains("USER"));
        assert_eq!(invocation.output_file, Some("answer.txt"));
        let schema: Value = serde_json::from_str(&invocation.files["schema.json"]).unwrap();
        assert_eq!(schema["additionalProperties"], Value::Bool(false));
    }

    #[test]
    fn api_key_mode_isolates_codex_home() {
        let mut run = input();
        run.auth = Auth::ApiKey;
        let invocation = invocation(&run, &context());
        let codex_home = path_string(&context().home_dir.join(".codex"));
        assert_eq!(invocation.env, [("CODEX_HOME".to_string(), codex_home)].into());
        assert_eq!(invocation.files["home/.codex/config.toml"], "");
        assert!(super::invocation(&input(), &context()).env.is_empty());
    }

    #[test]
    fn reads_the_last_message_and_drops_the_nulls_strict_mode_added() {
        let out = AgentOutput { output_file: Some("{\"name\":\"x\",\"css\":null}\n".into()), ..Default::default() };
        assert_eq!(parse(&out, &input()), Ok(GenerateResult { text: r#"{"name":"x"}"#.into(), model: "codex".into() }));
    }

    #[test]
    fn maps_a_login_failure() {
        let out = AgentOutput { exit_code: 1, stderr: "Error: not logged in".into(), ..Default::default() };
        assert!(parse(&out, &input()).unwrap_err().message.contains("codex login"));
    }
}
