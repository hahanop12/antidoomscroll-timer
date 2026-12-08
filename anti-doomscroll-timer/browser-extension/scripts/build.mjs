// Builds the extension into dist/chromium/, dist/firefox/ and dist/safari/ from
// one source. With --zip it also writes dist/anti-doomscroll-timer-<target>-<version>.zip
// for Chromium and Firefox. dist/safari/ is packed into the Safari app (see ../safari/).
import { build } from "esbuild";
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { version } = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
const base = JSON.parse(readFileSync(join(root, "src", "manifest.base.json"), "utf8"));
const zip = process.argv.includes("--zip");

function manifestFor(target) {
  const { key, browser_specific_settings, ...common } = base;
  const manifest = { ...common, version };
  if (target === "chromium") {
    // "key" pins the extension ID that the native-host manifest allows.
    return { ...manifest, key, minimum_chrome_version: "110", background: { service_worker: "background.js" } };
  }
  if (target === "safari") {
    // Safari ignores the Firefox ID; the extension belongs to its containing app.
    return {
      ...manifest,
      background: { service_worker: "background.js" },
      browser_specific_settings: { safari: { strict_min_version: "16.4" } },
    };
  }
  return { ...manifest, background: { scripts: ["background.js"] }, browser_specific_settings };
}

const targets = { chromium: ["chrome110"], firefox: ["firefox128"], safari: ["safari16"] };

for (const target of Object.keys(targets)) {
  const out = join(root, "dist", target);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  await build({
    entryPoints: [join(root, "src", "background.ts"), join(root, "src", "content.ts")],
    outdir: out,
    bundle: true,
    format: "iife",
    target: targets[target],
    logLevel: "warning",
  });
  cpSync(join(root, "icons"), join(out, "icons"), { recursive: true });
  writeFileSync(join(out, "manifest.json"), JSON.stringify(manifestFor(target), null, 2) + "\n");
  if (zip && target !== "safari") {
    const file = join(root, "dist", `anti-doomscroll-timer-${target}-${version}.zip`);
    rmSync(file, { force: true });
    execFileSync("zip", ["-qr", file, "."], { cwd: out });
    console.log(`zip: ${file}`);
  }
  console.log(`built dist/${target}/`);
}
