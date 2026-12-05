// SPDX-License-Identifier: MIT
// podvm T-2258: the shell lines that make the root of a container. One
// table: for each spec, the lines run under a stand-in `mount` and
// `hostname` on this host, and the rule is the same for each row: with
// --read-only the root is sealed after the last mount and before the
// payload, and a seal that does not hold ends the run with 125 and one
// line; without --read-only there is no seal. Run: `node --test` in
// tools/unkernel-oci.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { rootLines } from "../src/daemon.mjs";

const vol = (idx, dest, readOnly) => ({ idx, hostPath: `/host/v${idx}`, dest, readOnly });

const ROWS = [
  // name, read-only, volumes, tmpfs, file copies, the answer of the stand-in remount
  { name: "rw root", ro: false, vols: [vol(0, "/data", false)], tmpfs: [], files: 0, remount: "ok" },
  { name: "ro root alone", ro: true, vols: [], tmpfs: [], files: 0, remount: "ok" },
  {
    name: "ro root, volumes rw and ro, a tmpfs, a file",
    ro: true,
    vols: [vol(0, "/data", false), vol(1, "/cfg", true)],
    tmpfs: ["/run"],
    files: 1,
    remount: "ok",
  },
  { name: "ro root, the VM refuses the remount", ro: true, vols: [vol(0, "/data", false)], tmpfs: [], files: 0, remount: "fail" },
];

function stand_in(dir, remount) {
  const bin = path.join(dir, "bin");
  const log = path.join(dir, "mount.log");
  const mount = `#!/bin/sh
echo "$*" >> ${JSON.stringify(log)}
case "$*" in
  *remount,ro,bind*) ${remount === "fail" ? 'echo "mount: permission denied" >&2; exit 1' : "exit 0"} ;;
esac
exit 0
`;
  spawnSync("mkdir", ["-p", bin]);
  for (const [name, body] of [
    ["mount", mount],
    ["hostname", "#!/bin/sh\nexit 0\n"],
  ]) {
    writeFileSync(path.join(bin, name), body);
    chmodSync(path.join(bin, name), 0o755);
  }
  return { bin, log };
}

for (const row of ROWS) {
  test(`root lines: ${row.name}`, () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), "uk-root-lines-"));
    try {
      const runRoot = path.join(dir, "root");
      const spec = {
        root: { readonly: row.ro },
        mounts: row.tmpfs.map((d) => ({ type: "tmpfs", destination: d, options: ["nosuid"] })),
      };
      const fileCopies = Array.from({ length: row.files }, (_, i) => ({
        dest: `/etc/f${i}`,
        contentBase64: Buffer.from("x").toString("base64"),
      }));
      const lines = rootLines({
        spec,
        rootfs: dir,
        runRoot,
        runDir: path.join(dir, "run"),
        lower: "/ctr-root",
        dirMountPath: (idx) => `/ctr-m${idx}`,
        dirMounts: row.vols,
        fileCopies,
        hostname: "h",
        cwd: "/",
      });
      const seal = lines.findIndex((l) => l.includes("remount,ro,bind"));
      assert.equal(seal !== -1, row.ro, "a seal exactly with --read-only");

      const { bin, log } = stand_in(dir, row.remount);
      const r = spawnSync("/bin/sh", ["-c", [...lines, "echo PAYLOAD"].join("\n")], {
        env: { PATH: `${bin}:/usr/bin:/bin` },
        encoding: "utf8",
      });
      const calls = readFileSync(log, "utf8").trim().split("\n");
      if (!row.ro) {
        assert.equal(r.status, 0, r.stderr);
        assert.match(r.stdout, /PAYLOAD/);
        assert.ok(calls.every((c) => !c.includes("remount")));
        return;
      }
      // The seal is the last mount, after each volume, tmpfs and file.
      assert.match(calls.at(-1), /^-o remount,ro,bind /);
      // overlay, proc, sysfs, /dev, /dev/pts, /dev/shm, each tmpfs, each volume, the seal
      assert.equal(calls.length, 6 + row.tmpfs.length + row.vols.length + 1, calls.join("\n"));
      for (const v of row.vols) assert.ok(calls.some((c) => c.includes(`/ctr-m${v.idx}`)));
      const lastFile = lines.findLastIndex((l) => l.includes("base64 -d"));
      assert.ok(lastFile < seal, "the files are written before the seal");
      // The stand-in seals nothing, so either check refuses the run: the
      // payload never runs on a root that stays writable.
      assert.equal(r.status, 125);
      assert.doesNotMatch(r.stdout, /PAYLOAD/);
      const said = r.stderr.trim().split("\n");
      assert.equal(said.length, 1, r.stderr);
      assert.match(
        said[0],
        row.remount === "fail"
          ? /^unkernel-oci: --read-only: the VM did not make the root read-only, so the payload does not run: mount: permission denied$/
          : /^unkernel-oci: --read-only: .* a write to the root still works$/,
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
}
