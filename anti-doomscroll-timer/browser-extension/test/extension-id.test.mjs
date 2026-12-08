// The desktop app allows exactly one Chromium extension ID and one Firefox
// add-on ID. Both must match the manifest that is built here.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { extensionIdFromKey } from "../scripts/extension-id.mjs";

const base = JSON.parse(readFileSync(new URL("../src/manifest.base.json", import.meta.url), "utf8"));
const rust = readFileSync(new URL("../../desktop/src-tauri/src/native_host.rs", import.meta.url), "utf8");
const constant = (name) => rust.match(new RegExp(`pub const ${name}: &str = "([^"]+)"`))[1];

test("Chromium ID in the app matches the manifest key", () => {
  assert.equal(constant("CHROMIUM_EXTENSION_ID"), extensionIdFromKey(base.key));
});

test("Firefox ID in the app matches the manifest", () => {
  assert.equal(constant("FIREFOX_EXTENSION_ID"), base.browser_specific_settings.gecko.id);
});
