// Correlation id generation.
// Issue #1101: the SDK must stay isomorphic. Prefer the browser/Node 18+
// `globalThis.crypto.randomUUID()` and fall back to a small PRNG-based
// generator when the crypto API is unavailable, instead of importing
// node-only `crypto` (which breaks bundlers/Edge runtimes without polyfills).
// No `process.env` is read here.

function fallbackRandomUUID(): string {
  const bytes = new Uint8Array(16);
  for (let i = 0; i < bytes.length; i++) {
    bytes[i] = Math.floor(Math.random() * 256);
  }
  // RFC 4122 version 4: set the version (4 high bits of byte 6) and variant
  // (2 high bits of byte 8).
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = (b: number) => b.toString(16).padStart(2, '0');
  return `${hex(bytes[0])}${hex(bytes[1])}${hex(bytes[2])}${hex(bytes[3])}-` +
    `${hex(bytes[4])}${hex(bytes[5])}-${hex(bytes[6])}${hex(bytes[7])}-` +
    `${hex(bytes[8])}${hex(bytes[9])}-${hex(bytes[10])}${hex(bytes[11])}${hex(bytes[12])}${hex(bytes[13])}${hex(bytes[14])}${hex(bytes[15])}`;
}

/** Returns a version-4 correlation id, isomorphic across runtimes. */
export function correlationId(): string {
  if (typeof globalThis !== 'undefined' && globalThis.crypto?.randomUUID) {
    return globalThis.crypto.randomUUID();
  }
  return fallbackRandomUUID();
}

export { fallbackRandomUUID };
