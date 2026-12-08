// Builds the Safari web extension (an .appex) that the macOS app bundle
// carries in Contents/PlugIns. No Xcode project is needed: swiftc compiles the
// handler, the extension files come from ../browser-extension/dist/safari/,
// and the result is signed ad hoc ("Sign to Run Locally").
//
//   node build.mjs [target-triple]   -> build/AntiDoomscrollTimerSafari.appex
//   node build.mjs --test            -> runs test/main.swift
//
// Tauri sets TAURI_ENV_TARGET_TRIPLE; on non-Apple targets this does nothing.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const extensionDir = join(here, "..", "browser-extension");
const out = join(here, "build");
const name = "AntiDoomscrollTimerSafari";
const sources = ["SafariWebExtensionHandler.swift", "Forwarder.swift"].map((f) => join(here, "Extension", f));
const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { stdio: "inherit", ...opts });

if (process.platform !== "darwin") {
  console.log("safari: skipped (not macOS)");
  process.exit(0);
}

if (process.argv.includes("--test")) {
  mkdirSync(out, { recursive: true });
  const bin = join(out, "forwarder-test");
  run("xcrun", ["swiftc", "-O", "-o", bin, join(here, "Extension", "Forwarder.swift"), join(here, "test", "main.swift")]);
  run(bin, []);
  process.exit(0);
}

const triple =
  process.env.TAURI_ENV_TARGET_TRIPLE ||
  process.argv[2] ||
  execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (\S+)$/m)[1];
if (!triple.endsWith("apple-darwin")) {
  console.log(`safari: skipped (${triple})`);
  process.exit(0);
}
const archs = {
  "universal-apple-darwin": ["arm64", "x86_64"],
  "aarch64-apple-darwin": ["arm64"],
  "x86_64-apple-darwin": ["x86_64"],
}[triple];

// The web extension itself, built from the same sources as Chromium and Firefox.
run("npm", ["run", "build"], { cwd: extensionDir });

const { version } = JSON.parse(readFileSync(join(here, "..", "desktop", "src-tauri", "tauri.conf.json"), "utf8"));
const appex = join(out, `${name}.appex`);
const contents = join(appex, "Contents");
rmSync(appex, { recursive: true, force: true });
mkdirSync(join(contents, "MacOS"), { recursive: true });

const slices = archs.map((arch) => {
  const bin = join(out, `${name}-${arch}`);
  run("xcrun", [
    "swiftc", "-O",
    "-module-name", name,
    "-target", `${arch}-apple-macos12.0`,
    "-application-extension",
    "-parse-as-library",
    "-framework", "SafariServices",
    // App extensions start in NSExtensionMain, not in a main function.
    "-Xlinker", "-e", "-Xlinker", "_NSExtensionMain",
    "-o", bin,
    ...sources,
  ]);
  return bin;
});
run("lipo", ["-create", "-output", join(contents, "MacOS", name), ...slices]);

const plist = readFileSync(join(here, "Extension", "Info.plist"), "utf8").replaceAll("$(VERSION)", version);
writeFileSync(join(contents, "Info.plist"), plist);
cpSync(join(extensionDir, "dist", "safari"), join(contents, "Resources"), { recursive: true });

run("codesign", [
  "--force", "--sign", "-",
  "--entitlements", join(here, "Extension", "Extension.entitlements"),
  "--timestamp=none",
  appex,
]);
console.log(`safari: ${appex}`);
