//! The native messaging host: reads framed requests from Chrome, answers each one as soon as it
//! is ready, and stops every running agent when Chrome closes the connection (stdin ends).

use super::dispatch::Dispatcher;
use super::framing::{Decoded, FrameDecoder, encode_frame};
use crate::protocol::{BridgeError, ErrorKind, error_response};
use serde_json::Value;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

fn too_large(id: &str) -> Value {
    error_response(
        id,
        &BridgeError::new(
            ErrorKind::TooLarge,
            "The agent's answer is larger than Chrome accepts (1 MiB). Ask for a smaller change and try again.",
        ),
    )
}

fn unreadable() -> Value {
    error_response(
        "",
        &BridgeError::new(
            ErrorKind::BadRequest,
            "The bridge received a message it couldn't read. Update claymod-bridge and the extension to their latest versions.",
        ),
    )
}

/// The frame for an answer; one over 1 MiB becomes a short too-large error instead.
fn frame_for(response: &Value) -> Vec<u8> {
    encode_frame(response).unwrap_or_else(|_| {
        let id = response.get("id").and_then(Value::as_str).unwrap_or_default();
        // Why: the too-large error is a few hundred bytes; it always fits.
        encode_frame(&too_large(id)).expect("the too-large error fits in a frame")
    })
}

/// Sends messages the host pushes on its own (agent calls); false when a message is too large.
#[derive(Clone)]
pub struct Push(mpsc::UnboundedSender<Vec<u8>>);

impl Push {
    pub fn send(&self, message: &Value) -> bool {
        match encode_frame(message) {
            Ok(frame) => self.0.send(frame).is_ok(),
            Err(_) => false,
        }
    }
}

pub async fn run_host<R, W>(
    mut input: R,
    mut output: W,
    setup: impl FnOnce(Push) -> Arc<Dispatcher>,
    log: impl Fn(&str),
) where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (frames, mut queue) = mpsc::unbounded_channel::<Vec<u8>>();
    let writer = tokio::spawn(async move {
        while let Some(frame) = queue.recv().await {
            if output.write_all(&frame).await.is_err() || output.flush().await.is_err() {
                break;
            }
        }
    });
    let dispatcher = setup(Push(frames.clone()));
    let shutdown = CancellationToken::new();
    let mut tasks = tokio::task::JoinSet::new();
    let mut decoder = FrameDecoder::default();
    let mut chunk = vec![0u8; 64 * 1024];
    'reading: loop {
        let read = match input.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for frame in decoder.push(&chunk[..read]) {
            match frame {
                Decoded::Message(message) => {
                    let (dispatcher, shutdown, frames) = (dispatcher.clone(), shutdown.clone(), frames.clone());
                    tasks.spawn(async move {
                        let response = dispatcher.dispatch(message, &shutdown).await;
                        let _ = frames.send(frame_for(&response));
                    });
                }
                Decoded::InvalidJson => {
                    log("unreadable message: invalid-json");
                    let _ = frames.send(frame_for(&unreadable()));
                }
                Decoded::TooLarge(_) => {
                    log("unreadable message: too-large");
                    let _ = frames.send(frame_for(&unreadable()));
                    break 'reading;
                }
            }
        }
    }
    shutdown.cancel();
    if let Some(link) = &dispatcher.link {
        link.close().await;
    }
    while tasks.join_next().await.is_some() {}
    drop(frames);
    drop(dispatcher);
    let _ = writer.await;
}
