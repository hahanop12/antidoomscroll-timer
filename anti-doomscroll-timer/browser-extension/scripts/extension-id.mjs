import { createHash } from "node:crypto";

/** Chromium extension ID: first 32 hex digits of SHA-256(DER public key), mapped 0-f -> a-p. */
export function extensionIdFromKey(base64Key) {
  const hex = createHash("sha256").update(Buffer.from(base64Key, "base64")).digest("hex");
  return [...hex.slice(0, 32)].map((c) => String.fromCharCode(97 + parseInt(c, 16))).join("");
}
