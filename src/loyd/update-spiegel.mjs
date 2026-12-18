#!/usr/bin/env node
// loyd.gg Overlay – update bridge (2.2.0): puts a published GitHub release on loyd.gg, so the
// app's updater (src-tauri/src/loyd/update.rs, ENDPOINTS) finds it there first.
//
//   node src/loyd/update-spiegel.mjs <folder>              check only, write <folder>/loyd-latest.json
//   node src/loyd/update-spiegel.mjs <folder> --hochladen  and upload to Cloudflare R2 (wrangler)
//
// <folder> holds latest.json, loyd-overlay_<v>_x64-setup.exe and its .sig from the release
// (gh release download). The setup and its signature are taken as they are: the signature in
// latest.json must be the .sig file, byte for byte, and only the download address changes. The app
// checks every download against its key, so this script cannot make an update installable that
// the release did not sign.
//
// Upload order: setup and .sig first, latest.json last – latest.json never points to a file that
// is not there yet. Needs CLOUDFLARE_API_TOKEN, CLOUDFLARE_ACCOUNT_ID (secrets) and
// LOYD_UPDATE_BUCKET (the R2 bucket), from .github/workflows/loyd-update-spiegel.yml.
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

import { readFileSync, writeFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

/** Where the files are served (the app asks BASE + "latest.json" first). */
export const BASE = "https://loyd.gg/app/update/";
/** The R2 keys start like the address: app/update/… */
export const PREFIX = "app/update/";
/** Above this, Cloudflare Pages could not serve the file as a static file (R2 could). */
export const PAGES_LIMIT = 25 * 1024 * 1024;

const LONG = "public, max-age=31536000, immutable";
const SHORT = "public, max-age=60, must-revalidate";

/** The setup's name in a release of version `v`. */
export const setupName = (v) => `loyd-overlay_${v}_x64-setup.exe`;

/**
 * latest.json for loyd.gg from the release's: the same, the url on loyd.gg. Throws if the files
 * do not belong together. Returns { json, uploads } (uploads in the order to upload).
 */
export function mirror(latest, sig, size) {
  const v = latest?.version;
  if (typeof v !== "string" || !/^\d+\.\d+\.\d+$/.test(v)) throw new Error(`latest.json: Version „${v}“ ungültig`);
  const win = latest.platforms?.["windows-x86_64"];
  if (!win?.url || !win.url.endsWith("/" + setupName(v))) throw new Error(`latest.json: Adresse „${win?.url}“ passt nicht zu ${setupName(v)}`);
  if (!win.signature || win.signature.trim() !== String(sig).trim()) throw new Error("latest.json: Signatur ist nicht die der .sig-Datei");
  if (!(size > 0)) throw new Error("Setup-Datei leer");
  const url = `${BASE}${v}/${setupName(v)}`;
  const json = { ...latest, platforms: { ...latest.platforms, "windows-x86_64": { ...win, url } } };
  const uploads = [
    { file: setupName(v), key: `${PREFIX}${v}/${setupName(v)}`, type: "application/octet-stream", cache: LONG },
    { file: `${setupName(v)}.sig`, key: `${PREFIX}${v}/${setupName(v)}.sig`, type: "text/plain; charset=utf-8", cache: LONG },
    { file: "loyd-latest.json", key: `${PREFIX}latest.json`, type: "application/json; charset=utf-8", cache: SHORT },
  ];
  return { json, uploads, big: size > PAGES_LIMIT };
}

function main() {
  const dir = process.argv[2];
  if (!dir) throw new Error("Ordner fehlt: node src/loyd/update-spiegel.mjs <ordner> [--hochladen]");
  const latest = JSON.parse(readFileSync(join(dir, "latest.json"), "utf8"));
  const v = latest.version;
  const sig = readFileSync(join(dir, `${setupName(v)}.sig`), "utf8");
  const size = statSync(join(dir, setupName(v))).size;
  const { json, uploads, big } = mirror(latest, sig, size);
  writeFileSync(join(dir, "loyd-latest.json"), JSON.stringify(json, null, 2) + "\n");
  console.log(`✓ ${v}: Setup ${(size / 1048576).toFixed(1)} MiB, Signatur passt, Adresse ${json.platforms["windows-x86_64"].url}`);
  if (big) console.log("! Setup über 25 MiB: als statische Pages-Datei nicht möglich, R2 geht.");
  if (!process.argv.includes("--hochladen")) return;
  const bucket = process.env.LOYD_UPDATE_BUCKET;
  if (!bucket || !process.env.CLOUDFLARE_API_TOKEN || !process.env.CLOUDFLARE_ACCOUNT_ID) throw new Error("Zugang zu Cloudflare fehlt (Secrets/Variable)");
  for (const u of uploads) {
    execFileSync("npx", ["--yes", "wrangler@4", "r2", "object", "put", `${bucket}/${u.key}`, "--file", join(dir, u.file),
      "--content-type", u.type, "--cache-control", u.cache, "--remote"], { stdio: "inherit", shell: process.platform === "win32" });
    console.log(`✓ hochgeladen: ${u.key}`);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] || "").href) {
  try { main(); } catch (e) { console.error(`✗ ${e.message}`); process.exit(1); }
}
