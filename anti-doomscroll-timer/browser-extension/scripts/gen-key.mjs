// Generates the RSA key pair that pins the Chromium extension ID.
// Run once: node scripts/gen-key.mjs <path-for-private-key.pem>
// Prints the public key (goes into src/manifest.base.json as "key") and the
// extension ID derived from it (goes into the desktop app as CHROMIUM_EXTENSION_ID).
// The private key must never be committed.
import { generateKeyPairSync } from "node:crypto";
import { existsSync, writeFileSync } from "node:fs";
import { extensionIdFromKey } from "./extension-id.mjs";

const out = process.argv[2];
if (!out) {
  console.error("usage: node scripts/gen-key.mjs <private-key.pem>");
  process.exit(1);
}
if (existsSync(out)) {
  console.error(`${out} already exists, refusing to overwrite`);
  process.exit(1);
}
const { publicKey, privateKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
writeFileSync(out, privateKey.export({ type: "pkcs8", format: "pem" }), { mode: 0o600 });
const key = publicKey.export({ type: "spki", format: "der" }).toString("base64");
console.log(JSON.stringify({ key, id: extensionIdFromKey(key) }, null, 2));
