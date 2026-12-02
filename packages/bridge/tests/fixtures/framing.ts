/**
 * Chrome's native messaging framing, written independently of the bridge so the tests check the
 * Rust host against Chrome's format: a 32-bit native-endian byte length, then UTF-8 JSON.
 */
const LITTLE_ENDIAN = new Uint8Array(new Uint16Array([1]).buffer)[0] === 1;

export function encodeFrame(message: unknown): Uint8Array {
  const body = new TextEncoder().encode(JSON.stringify(message));
  const frame = new Uint8Array(4 + body.byteLength);
  new DataView(frame.buffer).setUint32(0, body.byteLength, LITTLE_ENDIAN);
  frame.set(body, 4);
  return frame;
}

export class FrameDecoder {
  private buffer = new Uint8Array(0);

  push(chunk: Uint8Array): unknown[] {
    const joined = new Uint8Array(this.buffer.byteLength + chunk.byteLength);
    joined.set(this.buffer, 0);
    joined.set(chunk, this.buffer.byteLength);
    this.buffer = joined;
    const messages: unknown[] = [];
    while (this.buffer.byteLength >= 4) {
      const size = new DataView(this.buffer.buffer, this.buffer.byteOffset, 4).getUint32(
        0,
        LITTLE_ENDIAN,
      );
      if (this.buffer.byteLength < 4 + size) break;
      messages.push(JSON.parse(new TextDecoder().decode(this.buffer.subarray(4, 4 + size))));
      this.buffer = this.buffer.slice(4 + size);
    }
    return messages;
  }
}
