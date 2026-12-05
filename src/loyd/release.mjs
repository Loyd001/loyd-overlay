// loyd.gg Overlay — publish on GitHub (Loyd001/loyd-overlay).
//
// Shows only what it would do, unless called with --wirklich. Nothing
// here runs by itself: Loyd gives the OK, then
//   node src/loyd/release.mjs --anlegen            (once: the repository)
//   node src/loyd/release.mjs                      (a release: dry run)
//   node src/loyd/release.mjs --wirklich           (a release: for real)
//   node src/loyd/release.mjs --anlegen --wirklich (the repository: for real)
//
// A release: branch `loyd` and the tag `overlay-v<version>` pushed to
// `origin`, then a GitHub release with the setup.exe, its .sig and
// latest.json (built by `npm run build:loyd`). Tags `overlay-v…`, not
// `v…`: A2Tools' tags stay apart, and A2Tools' release workflows
// (.github/workflows, on tags `v*`) never start.
//
// Before anything: never a capture, a Client.txt, a key or a log in the
// repository (checked over every tracked file).
//
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

export const OWNER = "Loyd001";
export const REPO = "loyd-overlay";
const FULL = `${OWNER}/${REPO}`;
const real = process.argv.includes("--wirklich");
const create = process.argv.includes("--anlegen");

const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], ...opts }).trim();
const tryRun = (cmd, args) => { try { return run(cmd, args); } catch { return null; } };
const step = (what, cmd, args) => {
  console.log(`${real ? "→" : "(würde)"} ${what}\n    ${cmd} ${args.join(" ")}`);
  if (real) execFileSync(cmd, args, { stdio: "inherit" });
};
const stop = (why) => { console.error(`STOPP: ${why}`); process.exit(1); };

/** Tracked paths that must never be public. */
export function forbidden(paths) {
  const bad = [/(^|\/)mitschnitte\//i, /client\.txt$/i, /\.key$/i, /\.password$/i, /\.pcapng?$/i, /(^|\/)packets_.*\.txt$/i,
    /credentials\.dat$/i, /guest\.dat$/i, /loyd-diagnose\.log$/i, /(^|\/)\.env$/i, /(^|\/)Sicherung\//];
  return paths.filter((p) => bad.some((r) => r.test(p)));
}

function checks() {
  const who = tryRun("gh", ["api", "user", "--jq", ".login"]);
  if (who !== OWNER) stop(`gh ist nicht als ${OWNER} angemeldet (${who ?? "nicht angemeldet"}): gh auth login`);
  const branch = run("git", ["rev-parse", "--abbrev-ref", "HEAD"]);
  if (branch !== "loyd") stop(`Branch ist ${branch}, nicht loyd`);
  if (run("git", ["status", "--porcelain"])) stop("Es gibt nicht committete Änderungen");
  const bad = forbidden(run("git", ["ls-files"]).split("\n"));
  if (bad.length) stop(`Diese Dateien dürfen nie öffentlich werden: ${bad.join(", ")}`);
  const inHistory = forbidden(run("git", ["log", "--all", "--name-only", "--pretty=format:"]).split("\n").filter(Boolean));
  if (inHistory.length) stop(`In der Git-Geschichte: ${[...new Set(inHistory)].join(", ")}`);
  console.log(`Geprüft: angemeldet als ${OWNER}, Branch loyd, alles committet, keine verbotenen Dateien (auch nicht in der Geschichte).`);
}

function createRepo() {
  if (tryRun("gh", ["repo", "view", FULL, "--json", "name"])) stop(`${FULL} gibt es schon`);
  step("Öffentliches Repository anlegen", "gh", ["repo", "create", FULL, "--public", "--disable-wiki",
    "--description", "loyd.gg Overlay – AION 2 DPS-Meter und Path of Exile 2 Begleiter. Fork von A2Tools DPS Meter (taengu), GPL-3.0."]);
  if (!tryRun("git", ["remote", "get-url", "origin"])) step("Remote origin setzen", "git", ["remote", "add", "origin", `https://github.com/${FULL}.git`]);
  step("Branch loyd hochladen", "git", ["push", "-u", "origin", "loyd"]);
  step("loyd als Hauptzweig", "gh", ["repo", "edit", FULL, "--default-branch", "loyd"]);
  // A2Tools' workflows need A2Tools' secrets and publish A2Tools' builds: off
  // until our own (the upstream merge) exists.
  step("GitHub Actions aus (A2Tools-Workflows)", "gh", ["api", "-X", "PUT", `repos/${FULL}/actions/permissions`, "-F", "enabled=false"]);
}

function release() {
  const version = JSON.parse(readFileSync("package.json", "utf8")).version;
  const tag = `overlay-v${version}`;
  const dir = join(process.env.CARGO_TARGET_DIR || "src-tauri/target-loyd", "release", "bundle", "nsis");
  const files = [`loyd-overlay_${version}_x64-setup.exe`, `loyd-overlay_${version}_x64-setup.exe.sig`, "latest.json"].map((f) => join(dir, f));
  for (const f of files) if (!existsSync(f)) stop(`Fehlt: ${f} (npm run build:loyd)`);
  const latest = JSON.parse(readFileSync(files[2], "utf8"));
  if (latest.version !== version) stop(`latest.json ist für ${latest.version}, nicht ${version}`);
  const url = latest.platforms?.["windows-x86_64"]?.url || "";
  if (!url.startsWith(`https://github.com/${FULL}/releases/download/${tag}/`)) stop(`latest.json zeigt auf ${url}`);
  if (!tryRun("gh", ["repo", "view", FULL, "--json", "name"])) stop(`${FULL} gibt es noch nicht (erst --anlegen)`);
  if (tryRun("gh", ["release", "view", tag, "--repo", FULL])) stop(`Release ${tag} gibt es schon`);
  const notes = JSON.parse(readFileSync("src/loyd/release-notes.json", "utf8"))[version] || {};
  const body = [`**Was ist neu?** ${notes.de || ""}`, "", `**What's new?** ${notes.en || ""}`, "", `**Quoi de neuf ?** ${notes.fr || ""}`, "",
    "Installieren: `" + `loyd-overlay_${version}_x64-setup.exe` + "` herunterladen und starten (nur für dich, keine Windows-Abfrage). Npcap wird für AION 2 gebraucht und separat installiert.",
    // 2.1.31: the setup's checksum (antivirus question: is it the real one?).
    "", "SHA-256 (setup.exe): `" + createHash("sha256").update(readFileSync(files[0])).digest("hex") + "`",
    "", "Fork von [A2Tools DPS Meter](https://github.com/taengu/A2Tools-DPS-Meter) von taengu, GPL-3.0-or-later. Nicht von NCSOFT, GGG oder A2Tools herausgegeben."].join("\n");
  if (!tryRun("git", ["rev-parse", "-q", "--verify", `refs/tags/${tag}`])) step(`Tag ${tag}`, "git", ["tag", "-a", tag, "-m", `loyd.gg Overlay ${version}`]);
  step("Branch und Tag hochladen", "git", ["push", "origin", "loyd", `refs/tags/${tag}`]);
  step(`Release ${tag} mit setup.exe, .sig, latest.json`, "gh", ["release", "create", tag, ...files, "--repo", FULL,
    "--title", `loyd.gg Overlay ${version}`, "--notes", body, "--latest"]);
}

if (process.argv[1] && process.argv[1].endsWith("release.mjs")) {
  console.log(real ? "ECHT: wird ausgeführt.\n" : "Probelauf: es passiert nichts (echt nur mit --wirklich).\n");
  checks();
  if (create) createRepo(); else release();
}
