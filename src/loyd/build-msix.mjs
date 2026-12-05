// loyd.gg Overlay – the Microsoft Store package (MSIX, x64), 2.1.34.
// Builds the app with the cargo feature `store` (own updater off) into its
// own target folder, lays out exe + tile pictures + AppxManifest.xml, packs it
// with makeappx. Signing: the Store signs it. For a local test only, with
// LOYD_MSIX_PFX (and LOYD_MSIX_PFX_PASSWORD) set, signtool signs it with that
// test certificate (its subject must be the publisher in the manifest).
//
//   node src/loyd/build-msix.mjs            (from app/)
//   LOYD_MSIX_SKIP_BUILD=1 …                (pack the exe already built)
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const msixVersion = `${version}.0`;
const target = process.env.LOYD_STORE_TARGET ? resolve(process.env.LOYD_STORE_TARGET) : resolve("src-tauri", "target-store");
mkdirSync(target, { recursive: true });

if (!process.env.LOYD_MSIX_SKIP_BUILD) {
  // No updater files: the Store updates it.
  const cfg = join(target, "loyd-store-config.json");
  writeFileSync(cfg, JSON.stringify({ bundle: { createUpdaterArtifacts: false } }));
  execFileSync("npx", ["tauri", "build", "--no-bundle", "--config", `"${cfg}"`, "--", "--no-default-features", "--features", "desktop,store"], {
    stdio: "inherit",
    env: { ...process.env, CARGO_TARGET_DIR: target },
    shell: true,
  });
}

// The Windows SDK's tools (newest version there).
const kits = "C:/Program Files (x86)/Windows Kits/10/bin";
const sdk = readdirSync(kits).filter((d) => /^10\./.test(d) && existsSync(join(kits, d, "x64", "makeappx.exe"))).sort().pop();
if (!sdk) throw new Error("Windows SDK (makeappx.exe) not found");
const tool = (n) => join(kits, sdk, "x64", n);

const layout = join(target, "msix-layout");
rmSync(layout, { recursive: true, force: true });
mkdirSync(join(layout, "Assets"), { recursive: true });
copyFileSync(join(target, "release", "loyd-overlay.exe"), join(layout, "loyd-overlay.exe"));
writeFileSync(join(layout, "AppxManifest.xml"), readFileSync("src/loyd/store/AppxManifest.xml", "utf8").replaceAll("{VERSION}", msixVersion));

// Tile pictures from the logo (square ones, and the wide tile with the logo in the middle).
const logo = resolve("src/loyd/icon-source.png");
const sizes = { StoreLogo: [50, 50], Square44x44Logo: [44, 44], Square71x71Logo: [71, 71], Square150x150Logo: [150, 150], Square310x310Logo: [310, 310], Wide310x150Logo: [310, 150] };
const ps = Object.entries(sizes).map(([n, [w, h]]) => {
  const s = Math.min(w, h);
  return `$b=New-Object System.Drawing.Bitmap ${w},${h}; $g=[System.Drawing.Graphics]::FromImage($b); $g.InterpolationMode='HighQualityBicubic'; $g.DrawImage($src, ${Math.round((w - s) / 2)}, ${Math.round((h - s) / 2)}, ${s}, ${s}); $b.Save('${join(layout, "Assets", n + ".png")}', [System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose();`;
}).join(" ");
execFileSync("powershell", ["-NoProfile", "-Command", `Add-Type -AssemblyName System.Drawing; $src=[System.Drawing.Image]::FromFile('${logo}'); ${ps} $src.Dispose()`], { stdio: "inherit" });

const outDir = join(target, "msix");
mkdirSync(outDir, { recursive: true });
const out = join(outDir, `loyd.gg_${msixVersion}_x64.msix`);
execFileSync(tool("makeappx.exe"), ["pack", "/d", layout, "/p", out, "/o"], { stdio: "inherit" });

const pfx = process.env.LOYD_MSIX_PFX;
if (pfx && existsSync(pfx)) {
  execFileSync(tool("signtool.exe"), ["sign", "/fd", "SHA256", "/f", pfx, ...(process.env.LOYD_MSIX_PFX_PASSWORD ? ["/p", process.env.LOYD_MSIX_PFX_PASSWORD] : []), out], { stdio: "inherit" });
  console.log("signed with the test certificate (local test only – the Store signs the upload)");
}
console.log(`MSIX ${msixVersion} -> ${out}`);
