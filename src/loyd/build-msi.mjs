// loyd.gg Overlay — build the installers and the update files.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// `npm run build:loyd`: the offline build (no a2tools.app) plus loyd-net
// (loyd.gg data files, our updater), then plain names:
//   loyd-overlay_<v>_x64.msi          (for all users, needs admin to install)
//   loyd-overlay_<v>_x64-setup.exe    (NSIS, for the current user: no Windows
//                                      prompt, also for automatic updates)
//   loyd-overlay_<v>_x64-setup.exe.sig, latest.json  (the update files)
//
// Signing: the update key lies OUTSIDE the project (never in Git):
//   LOYD_UPDATER_KEY (default %USERPROFILE%\.loyd-overlay-keys\updater.key),
//   its password in the same place + ".password". Without it the installers
//   are built, but no update files.
// LOYD_RELEASE_URL: where the installer will be downloaded from (latest.json);
//   default the GitHub release of this version (Loyd001/loyd-overlay, tag
//   overlay-v<version>: not v<version>, A2Tools' tags and release workflows).
// LOYD_BUILD_CONFIG: extra tauri config (JSON), e.g. a local update server
//   for a test build. CARGO_TARGET_DIR is honoured.

import { execFileSync } from "node:child_process";
import { readdirSync, renameSync, existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { homedir } from "node:os";

const pkg = JSON.parse(readFileSync("package.json", "utf8"));
const version = pkg.version;
const keyPath = process.env.LOYD_UPDATER_KEY || join(homedir(), ".loyd-overlay-keys", "updater.key");
const env = { ...process.env };
const config = process.env.LOYD_BUILD_CONFIG ? [JSON.parse(process.env.LOYD_BUILD_CONFIG)] : [];
if (existsSync(keyPath)) {
  env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(keyPath, "utf8").trim();
  const pw = keyPath + ".password";
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = existsSync(pw) ? readFileSync(pw, "utf8").trim() : "";
} else {
  console.warn(`No update key at ${keyPath}: installers only, no update files.`);
  config.push({ bundle: { createUpdaterArtifacts: false } });
}
// Each as a file: the shell would eat the quotes of inline JSON.
const target0 = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : resolve("src-tauri", "target");
mkdirSync(target0, { recursive: true });
const configArgs = config.flatMap((c, i) => {
  const file = join(target0, `loyd-build-config-${i}.json`);
  writeFileSync(file, JSON.stringify(c));
  return ["--config", `"${file}"`];
});
// The build data and its pictures from loyd.gg (kept as they are offline).
execFileSync("node", ["src/loyd/fetch-poe2.mjs"], { stdio: "inherit" });
execFileSync("npx", ["tauri", "build", ...configArgs, "--", "--no-default-features", "--features", "desktop,loyd-net"], {
  stdio: "inherit",
  env,
  shell: true,
});

const target = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : resolve("src-tauri", "target");
const plain = (dir, re, name) => {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const file of readdirSync(dir)) {
    const m = re.exec(file);
    if (!m) continue;
    const to = name(m);
    renameSync(join(dir, file), join(dir, to));
    console.log(`${file} -> ${to}`);
    out.push(to);
  }
  return out;
};
const msiDir = join(target, "release", "bundle", "msi");
const nsisDir = join(target, "release", "bundle", "nsis");
plain(msiDir, /^loyd\.gg Overlay_(.+?)_(x64|x86|arm64)_[a-z]{2}-[A-Z]{2}\.msi(\.sig)?$/, (m) => `loyd-overlay_${m[1]}_${m[2]}.msi${m[3] || ""}`);
plain(nsisDir, /^loyd\.gg Overlay_(.+?)_(x64|x86|arm64)-setup\.exe(\.sig)?$/, (m) => `loyd-overlay_${m[1]}_${m[2]}-setup.exe${m[3] || ""}`);

// latest.json for the updater: the NSIS installer (no Windows prompt).
const setup = `loyd-overlay_${version}_x64-setup.exe`;
const sig = join(nsisDir, setup + ".sig");
if (existsSync(sig)) {
  const notesAll = JSON.parse(readFileSync("src/loyd/release-notes.json", "utf8"));
  const notes = notesAll[version] || {};
  const base = process.env.LOYD_RELEASE_URL || `https://github.com/Loyd001/loyd-overlay/releases/download/overlay-v${version}`;
  const latest = {
    version,
    notes: JSON.stringify(notes),
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature: readFileSync(sig, "utf8").trim(), url: `${base}/${setup}` } },
  };
  writeFileSync(join(nsisDir, "latest.json"), JSON.stringify(latest, null, 2) + "\n");
  console.log(`latest.json for ${version} -> ${base}/${setup}`);
}

// 2.1.34: the Microsoft Store package too (MSIX, its own target folder; the
// Store signs it). LOYD_STORE=0 skips it.
if (process.env.LOYD_STORE !== "0") {
  const storeEnv = { ...process.env };
  delete storeEnv.TAURI_SIGNING_PRIVATE_KEY;
  delete storeEnv.TAURI_SIGNING_PRIVATE_KEY_PASSWORD;
  execFileSync("node", ["src/loyd/build-msix.mjs"], { stdio: "inherit", env: storeEnv });
}
