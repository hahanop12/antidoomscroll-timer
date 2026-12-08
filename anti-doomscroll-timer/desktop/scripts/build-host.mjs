// Builds adt-host and puts it where Tauri expects the sidecar:
// src-tauri/binaries/adt-host-<target-triple>[.exe]
// Tauri sets TAURI_ENV_TARGET_TRIPLE for before*Command; otherwise the host triple is used.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const workspace = join(here, "..", "..");
const binaries = join(here, "..", "src-tauri", "binaries");

const hostTriple = () =>
  execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (\S+)$/m)[1];
const triple = process.env.TAURI_ENV_TARGET_TRIPLE || process.argv[2] || hostTriple();
const exe = triple.includes("windows") ? ".exe" : "";

function build(target) {
  execFileSync("cargo", ["build", "-p", "adt-host", "--release", "--target", target], {
    cwd: workspace,
    stdio: "inherit",
  });
  return join(workspace, "target", target, "release", `adt-host${exe}`);
}

mkdirSync(binaries, { recursive: true });
const out = join(binaries, `adt-host-${triple}${exe}`);
if (triple === "universal-apple-darwin") {
  // Tauri compiles each architecture separately and wants a sidecar for each,
  // then bundles the lipo'd universal one.
  const archs = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
  const parts = archs.map(build);
  archs.forEach((arch, i) => copyFileSync(parts[i], join(binaries, `adt-host-${arch}`)));
  execFileSync("lipo", ["-create", "-output", out, ...parts], { stdio: "inherit" });
} else {
  copyFileSync(build(triple), out);
}
console.log(`adt-host -> ${out}`);
