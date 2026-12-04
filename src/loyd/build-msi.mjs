// loyd.gg Overlay — build the private (offline) MSI and give it a plain name.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
//
// `npm run build:loyd`: the offline build (no a2tools.app, nothing online),
// then `loyd.gg Overlay_<version>_x64_de-DE.msi` -> `loyd-overlay_<version>_x64.msi`.
// CARGO_TARGET_DIR is honoured (a running meter locks target/release).

import { execSync } from "node:child_process";
import { readdirSync, renameSync, existsSync } from "node:fs";
import { join, resolve } from "node:path";

// Offline build plus loyd-net (loyd.gg data files only; no A2Tools services).
execSync("npx tauri build -- --no-default-features --features desktop,loyd-net", { stdio: "inherit" });

const target = process.env.CARGO_TARGET_DIR
  ? resolve(process.env.CARGO_TARGET_DIR)
  : resolve("src-tauri", "target");
const dir = join(target, "release", "bundle", "msi");
if (!existsSync(dir)) throw new Error(`no MSI folder: ${dir}`);
for (const name of readdirSync(dir)) {
  const m = /^loyd\.gg Overlay_(.+?)_(x64|x86|arm64)_[a-z]{2}-[A-Z]{2}\.msi$/.exec(name);
  if (!m) continue;
  const plain = `loyd-overlay_${m[1]}_${m[2]}.msi`;
  renameSync(join(dir, name), join(dir, plain));
  console.log(`${name} -> ${plain}`);
}
