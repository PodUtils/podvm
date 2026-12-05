// TODO/enter.md T-2259: the state directory of the runtime is the private
// directory that the warm daemon takes, so a run with no XDG_RUNTIME_DIR
// finds the daemon; a wide or foreign directory is refused, never used.
import { test } from "node:test";
import assert from "node:assert/strict";
import { chmodSync, mkdtempSync, mkdirSync, rmSync, statSync, symlinkSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { privateDir } from "../src/daemon.mjs";

test("privateDir makes 0700, narrows a wide directory of this user, and refuses a link", () => {
  const base = mkdtempSync(path.join(os.tmpdir(), "uk-priv-"));
  try {
    const rows = [
      { name: "new", prep: () => {}, ok: true },
      { name: "wide", prep: (d) => { mkdirSync(d); chmodSync(d, 0o755); }, ok: true },
      { name: "own0700", prep: (d) => { mkdirSync(d, { mode: 0o700 }); }, ok: true },
      { name: "link", prep: (d) => { mkdirSync(d + "-t", { mode: 0o700 }); symlinkSync(d + "-t", d); }, ok: false },
    ];
    for (const r of rows) {
      const d = path.join(base, r.name);
      r.prep(d);
      if (r.ok) {
        assert.equal(privateDir(d), d, r.name);
        assert.equal(statSync(d).mode & 0o777, 0o700, r.name);
      } else {
        assert.throws(() => privateDir(d), /mode 0700/, r.name);
      }
    }
  } finally {
    rmSync(base, { recursive: true, force: true });
  }
});
