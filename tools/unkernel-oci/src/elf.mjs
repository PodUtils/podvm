// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 `src/foreign.mjs` (MIT): the ELF machine of a
// file and the resolution of a path inside a root. Changed for podvm: the
// read takes the first 20 bytes only, and each machine that unkernel does
// not run is named, so that the runtime refuses it instead of running it.
import { closeSync, lstatSync, openSync, readSync, readlinkSync } from "node:fs";
import path from "node:path";

const MACHINES = new Map([
  [183, "aarch64"],
  [243, "riscv64"],
  [258, "loongarch64"],
  [62, "x86_64"],
  [3, "i386"],
  [40, "arm"],
  [21, "ppc64"],
  [22, "s390x"],
]);

/** The architecture of an ELF file, or null for a file that is not ELF. */
export function detectElfArch(filePath) {
  let fd;
  try {
    fd = openSync(filePath, "r");
    const b = Buffer.alloc(20);
    if (readSync(fd, b, 0, 20, 0) < 20) return null;
    if (b[0] !== 0x7f || b[1] !== 0x45 || b[2] !== 0x4c || b[3] !== 0x46) return null;
    const machine = b[5] === 2 ? b.readUInt16BE(18) : b.readUInt16LE(18);
    return MACHINES.get(machine) || `elf-machine-${machine}`;
  } catch {
    return null;
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

/** Resolve symbolic links inside a root directory without leaving it. */
export function resolveInRoot(rootDir, guestPath, depth = 0) {
  if (depth > 20) throw new Error(`symlink loop resolving ${guestPath}`);
  const norm = path.posix.normalize("/" + guestPath);
  const parts = norm.split("/").filter(Boolean);
  let cur = "/";
  for (let i = 0; i < parts.length; i++) {
    cur = path.posix.join(cur, parts[i]);
    const hostP = path.join(rootDir, cur);
    let st;
    try {
      st = lstatSync(hostP);
    } catch {
      continue;
    }
    if (st.isSymbolicLink()) {
      const target = readlinkSync(hostP);
      const next = target.startsWith("/") ? target : path.posix.join(path.posix.dirname(cur), target);
      const rest = parts.slice(i + 1).join("/");
      return resolveInRoot(rootDir, rest ? path.posix.join(next, rest) : next, depth + 1);
    }
  }
  return path.join(rootDir, cur);
}
