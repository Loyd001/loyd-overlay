// Tests for update-spiegel.mjs: node --test src/loyd/update-spiegel.test.mjs
// Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
// Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.
import test from "node:test";
import assert from "node:assert/strict";
import { mirror, setupName } from "./update-spiegel.mjs";

const gh = "https://github.com/Loyd001/loyd-overlay/releases/download/overlay-v2.2.0/";
const latest = (over = {}) => ({
  version: "2.2.0", notes: "{\"de\":\"x\"}", pub_date: "2026-12-18T00:00:00Z",
  platforms: { "windows-x86_64": { signature: "SIG", url: gh + setupName("2.2.0"), ...over } },
});

test("only the address changes, everything else stays", () => {
  const { json, uploads } = mirror(latest(), "SIG\n", 7_523_309);
  assert.equal(json.platforms["windows-x86_64"].url, "https://loyd.gg/app/update/2.2.0/loyd-overlay_2.2.0_x64-setup.exe");
  assert.equal(json.platforms["windows-x86_64"].signature, "SIG");
  assert.equal(json.version, "2.2.0");
  assert.equal(json.notes, "{\"de\":\"x\"}");
  assert.deepEqual(uploads.map((u) => u.key), [
    "app/update/2.2.0/loyd-overlay_2.2.0_x64-setup.exe",
    "app/update/2.2.0/loyd-overlay_2.2.0_x64-setup.exe.sig",
    "app/update/latest.json",
  ], "latest.json last");
  assert.match(uploads[2].cache, /max-age=60/);
  assert.match(uploads[0].cache, /immutable/);
});

test("files that do not belong together stop it", () => {
  assert.throws(() => mirror(latest(), "OTHER", 1), /Signatur/);
  assert.throws(() => mirror(latest({ signature: "" }), "", 1), /Signatur/);
  assert.throws(() => mirror(latest({ url: gh + "anything.exe" }), "SIG", 1), /Adresse/);
  assert.throws(() => mirror({ ...latest(), version: "2.2" }, "SIG", 1), /Version/);
  assert.throws(() => mirror(latest(), "SIG", 0), /leer/);
});
