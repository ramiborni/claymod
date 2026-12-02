//! Chrome native messaging framing: each message is UTF-8 JSON preceded by its byte length as a
//! 32-bit unsigned integer in native byte order.
//! https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging

use crate::shared::SHARED;
use serde_json::Value;

/// Chrome sends at most 64 MiB to a host. A larger header means the stream is corrupt.
pub const MAX_INCOMING_BYTES: usize = 64 * 1024 * 1024;
const HEADER_BYTES: usize = 4;

/// Encodes one message, refusing anything Chrome would reject (over 1 MiB of JSON).
pub fn encode_frame(message: &Value) -> Result<Vec<u8>, usize> {
    encode_frame_with(message, SHARED.max_host_message_bytes)
}

pub fn encode_frame_with(message: &Value, max_bytes: usize) -> Result<Vec<u8>, usize> {
    let body = serde_json::to_vec(message).map_err(|_| 0usize)?;
    if body.len() > max_bytes {
        return Err(body.len());
    }
    // Why: the check above keeps the length far below u32::MAX.
    let length = u32::try_from(body.len()).map_err(|_| body.len())?;
    let mut frame = Vec::with_capacity(HEADER_BYTES + body.len());
    frame.extend_from_slice(&length.to_ne_bytes());
    frame.extend_from_slice(&body);
    Ok(frame)
}

#[derive(Debug, PartialEq)]
pub enum Decoded {
    Message(Value),
    InvalidJson,
    /// Fatal: the stream can't be resynchronised.
    TooLarge(usize),
}

/// Turns a byte stream into messages. Chunks can split a header or a body anywhere, including
/// inside a multibyte character.
pub struct FrameDecoder {
    buffer: Vec<u8>,
    max_bytes: usize,
    failed: bool,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new(MAX_INCOMING_BYTES)
    }
}

impl FrameDecoder {
    pub fn new(max_bytes: usize) -> Self {
        Self { buffer: Vec::new(), max_bytes, failed: false }
    }

    pub fn push(&mut self, chunk: &[u8]) -> Vec<Decoded> {
        if self.failed {
            return vec![];
        }
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        while self.buffer.len() >= HEADER_BYTES {
            let mut header = [0u8; HEADER_BYTES];
            header.copy_from_slice(&self.buffer[..HEADER_BYTES]);
            let size = u32::from_ne_bytes(header) as usize;
            if size > self.max_bytes {
                self.failed = true;
                frames.push(Decoded::TooLarge(size));
                return frames;
            }
            if self.buffer.len() < HEADER_BYTES + size {
                break;
            }
            let body: Vec<u8> = self.buffer.drain(..HEADER_BYTES + size).skip(HEADER_BYTES).collect();
            frames.push(match std::str::from_utf8(&body).ok().and_then(|text| serde_json::from_str(text).ok()) {
                Some(value) => Decoded::Message(value),
                None => Decoded::InvalidJson,
            });
        }
        frames
    }

    /// Bytes received but not yet part of a whole message.
    #[cfg(test)]
    pub fn pending_bytes(&self) -> usize {
        self.buffer.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(message: Value) -> Vec<u8> {
        encode_frame(&message).unwrap()
    }

    fn header(size: u32) -> Vec<u8> {
        size.to_ne_bytes().to_vec()
    }

    #[test]
    fn prefixes_the_utf8_byte_length_in_native_byte_order() {
        let frame = frame(json!({ "a": "é" }));
        let body = r#"{"a":"é"}"#.as_bytes();
        assert_eq!(&frame[..4], &header(body.len() as u32)[..]);
        assert_eq!(&frame[4..], body);
    }

    #[test]
    fn refuses_messages_over_1_mib_and_accepts_exactly_the_limit() {
        let max = SHARED.max_host_message_bytes;
        assert!(encode_frame(&json!({ "text": "x".repeat(max) })).unwrap_err() > max);
        let overhead = r#"{"t":""}"#.len();
        assert!(encode_frame(&json!({ "t": "x".repeat(max - overhead) })).is_ok());
    }

    #[test]
    fn decodes_several_messages_from_one_chunk() {
        let mut decoder = FrameDecoder::default();
        let chunk = [frame(json!({ "n": 1 })), frame(json!({ "n": 2 }))].concat();
        assert_eq!(
            decoder.push(&chunk),
            vec![Decoded::Message(json!({ "n": 1 })), Decoded::Message(json!({ "n": 2 }))]
        );
    }

    #[test]
    fn reassembles_messages_split_byte_by_byte_including_multibyte_characters() {
        let mut decoder = FrameDecoder::default();
        let mut out = vec![];
        for byte in frame(json!({ "text": "naïve 🧱 mod" })) {
            out.extend(decoder.push(&[byte]));
        }
        assert_eq!(out, vec![Decoded::Message(json!({ "text": "naïve 🧱 mod" }))]);
        assert_eq!(decoder.pending_bytes(), 0);
    }

    #[test]
    fn keeps_a_partial_header_until_the_rest_arrives() {
        let mut decoder = FrameDecoder::default();
        let frame = frame(json!({ "ok": true }));
        assert!(decoder.push(&frame[..2]).is_empty());
        assert_eq!(decoder.pending_bytes(), 2);
        assert_eq!(decoder.push(&frame[2..]), vec![Decoded::Message(json!({ "ok": true }))]);
    }

    #[test]
    fn reports_invalid_json_and_invalid_utf8_and_keeps_going() {
        let mut decoder = FrameDecoder::default();
        let input =
            [header(5), b"{nope".to_vec(), header(1), vec![0xff], header(0), frame(json!({ "after": 1 }))].concat();
        assert_eq!(
            decoder.push(&input),
            vec![
                Decoded::InvalidJson,
                Decoded::InvalidJson,
                Decoded::InvalidJson,
                Decoded::Message(json!({ "after": 1 }))
            ]
        );
    }

    #[test]
    fn stops_for_good_when_a_header_announces_more_than_the_limit() {
        let mut decoder = FrameDecoder::new(16);
        assert_eq!(decoder.push(&header(17)), vec![Decoded::TooLarge(17)]);
        assert!(decoder.push(&frame(json!({}))).is_empty());
    }
}
