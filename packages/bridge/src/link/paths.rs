//! Where the native host listens for `claymod-bridge mcp`. On macOS and Linux a Unix socket in
//! Claymod's settings folder (mode 0700); on Windows a named pipe per user. Either way a random
//! token, readable only by the user, must accompany every call.

use crate::platform::{Machine, Platform};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct LinkPaths {
    pub socket: String,
    pub token: PathBuf,
    pub dir: PathBuf,
}

pub fn link_paths(machine: &Machine) -> LinkPaths {
    let dir = machine.config_dir();
    let user: String = machine
        .env
        .get("USERNAME")
        .map_or("user", String::as_str)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' })
        .collect();
    let socket = match machine.platform {
        Platform::Windows => format!(r"\\.\pipe\claymod-bridge-{user}"),
        _ => crate::runners::path_string(&dir.join("mcp.sock")),
    };
    LinkPaths { socket, token: dir.join("mcp-token"), dir }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;

    fn machine(platform: Platform, env: &[(&str, &str)]) -> Machine {
        let env: Env = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Machine { platform, home: PathBuf::from("/home/ada"), env }
    }

    #[test]
    fn uses_a_socket_in_the_settings_folder_on_linux() {
        let paths = link_paths(&machine(Platform::Linux, &[]));
        let dir = PathBuf::from("/home/ada").join(".config").join("claymod");
        assert_eq!(paths.socket, crate::runners::path_string(&dir.join("mcp.sock")));
        assert_eq!(paths.token, dir.join("mcp-token"));
    }

    #[test]
    fn uses_a_per_user_named_pipe_on_windows_with_a_safe_name() {
        let paths = link_paths(&machine(Platform::Windows, &[("USERNAME", "Ada L/x"), ("APPDATA", "C:/A")]));
        assert_eq!(paths.socket, r"\\.\pipe\claymod-bridge-Ada_L_x");
    }
}
