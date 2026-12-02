//! Starting an agent process: stdin text in, capped stdout/stderr out, killed on cancel.

use crate::env::Env;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

/// Keeps a runaway agent from filling memory; real answers are a few kilobytes.
pub const MAX_CAPTURE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct SpawnRequest {
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub env: Env,
    pub stdin: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpawnResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Runs a command until it exits or `cancel` fires (then kills it and returns).
pub type Spawn = Arc<dyn Fn(SpawnRequest, CancellationToken) -> BoxFuture<SpawnResult> + Send + Sync>;

pub fn system_spawn() -> Spawn {
    Arc::new(|request, cancel| Box::pin(run(request, cancel)))
}

async fn read_capped(mut stream: impl AsyncRead + Unpin) -> String {
    let mut kept = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    while let Ok(n) = stream.read(&mut chunk).await {
        if n == 0 {
            break;
        }
        let room = MAX_CAPTURE_BYTES.saturating_sub(kept.len());
        kept.extend_from_slice(&chunk[..n.min(room)]);
    }
    String::from_utf8_lossy(&kept).into_owned()
}

async fn run(request: SpawnRequest, cancel: CancellationToken) -> SpawnResult {
    let Some((program, args)) = request.command.split_first() else {
        return SpawnResult { exit_code: -1, ..Default::default() };
    };
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .current_dir(&request.cwd)
        .env_clear()
        .envs(&request.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up.
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return SpawnResult { exit_code: -1, stderr: error.to_string(), ..Default::default() },
    };
    let stdin = child.stdin.take();
    let input = request.stdin;
    let writing = async move {
        if let Some(mut stdin) = stdin {
            // The agent may exit before reading its input; its exit code and stderr explain why.
            let _ = stdin.write_all(input.as_bytes()).await;
        }
    };
    let stdout = child.stdout.take().map(read_capped);
    let stderr = child.stderr.take().map(read_capped);
    let collect = async {
        let (_, out, err) =
            tokio::join!(writing, async { if let Some(s) = stdout { s.await } else { String::new() } }, async {
                if let Some(s) = stderr { s.await } else { String::new() }
            });
        (out, err)
    };
    tokio::pin!(collect);
    let (stdout, stderr) = tokio::select! {
        output = &mut collect => output,
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            // A grandchild may still hold the pipes open; don't wait for it.
            tokio::time::timeout(std::time::Duration::from_secs(2), collect).await.unwrap_or_default()
        }
    };
    let exit_code = tokio::select! {
        status = child.wait() => status.ok().and_then(|s| s.code()).unwrap_or(-1),
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            -1
        }
    };
    SpawnResult { exit_code, stdout, stderr }
}
