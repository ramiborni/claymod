//! Building the actual command line, within the OS's limits.

use crate::platform::Platform;

#[derive(Debug, PartialEq, Eq)]
pub enum CommandLineError {
    TooLong,
    UnsafeForCmd,
}

/// Linux caps one argument at 128 KiB; Windows caps the whole command line at 32,767
/// characters. Prompts normally go on stdin, but Antigravity takes its prompt as an argument.
pub fn max_argument_chars(platform: Platform) -> usize {
    if platform == Platform::Windows { 32_000 } else { 120_000 }
}

/// npm installs CLIs on Windows as .cmd shims, which only cmd.exe can start. cmd.exe expands %
/// and treats quotes specially, so arguments with those characters (or line breaks) are refused
/// rather than escaped.
pub fn command_line(executable: &str, args: &[String], platform: Platform) -> Result<Vec<String>, CommandLineError> {
    let windows = platform == Platform::Windows;
    let total = executable.chars().count() + args.iter().map(|a| a.chars().count() + 3).sum::<usize>();
    let longest = args.iter().map(|a| a.chars().count()).max().unwrap_or(0);
    if (if windows { total } else { longest }) > max_argument_chars(platform) {
        return Err(CommandLineError::TooLong);
    }
    let lower = executable.to_ascii_lowercase();
    let mut all = vec![executable.to_string()];
    all.extend(args.iter().cloned());
    if !windows || !(lower.ends_with(".cmd") || lower.ends_with(".bat")) {
        return Ok(all);
    }
    if all.iter().any(|arg| arg.contains(['"', '%', '\r', '\n'])) {
        return Err(CommandLineError::UnsafeForCmd);
    }
    let quoted: Vec<String> = all.iter().map(|arg| format!("\"{arg}\"")).collect();
    Ok(["cmd.exe", "/d", "/s", "/c"]
        .map(String::from)
        .into_iter()
        .chain([format!("\"{}\"", quoted.join(" "))])
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn runs_executables_directly() {
        assert_eq!(
            command_line("/bin/claude", &strings(&["-p"]), Platform::Linux),
            Ok(strings(&["/bin/claude", "-p"]))
        );
    }

    #[test]
    fn starts_windows_cmd_shims_through_cmd_exe_with_quoted_arguments() {
        let line = command_line("C:\\npm\\codex.cmd", &strings(&["exec", "-C", "C:\\Temp\\a b"]), Platform::Windows);
        assert_eq!(
            line,
            Ok(strings(&["cmd.exe", "/d", "/s", "/c", "\"\"C:\\npm\\codex.cmd\" \"exec\" \"-C\" \"C:\\Temp\\a b\"\""]))
        );
    }

    #[test]
    fn refuses_arguments_cmd_exe_would_reinterpret() {
        assert_eq!(
            command_line("x.cmd", &strings(&[r#"{"a":1}"#]), Platform::Windows),
            Err(CommandLineError::UnsafeForCmd)
        );
        assert!(command_line("x.cmd", &strings(&["100%"]), Platform::Windows).is_err());
    }

    #[test]
    fn refuses_arguments_over_the_os_limit() {
        assert_eq!(command_line("agy", &["x".repeat(130_000)], Platform::Linux), Err(CommandLineError::TooLong));
        assert!(command_line("agy.exe", &["x".repeat(33_000)], Platform::Windows).is_err());
    }
}
