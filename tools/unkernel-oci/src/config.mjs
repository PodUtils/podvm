// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
import { existsSync, mkdirSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const VERSION = "0.2.0";
const PKG_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function customKernelPath() {
  if (process.env.UNKERNEL_KERNEL_WASM) {
    return path.resolve(process.env.UNKERNEL_KERNEL_WASM);
  }
  const built = path.join(PKG_ROOT, "dist", "unkernel-cross.wasm");
  return existsSync(built) ? built : null;
}

export function defaultCacheDir() {
  const base =
    process.env.UNKERNEL_CROSS_CACHE ||
    process.env.UNKERNEL_CACHE_DIR ||
    path.join(process.env.XDG_CACHE_HOME || path.join(os.homedir(), ".cache"), "unkernel-oci");
  mkdirSync(base, { recursive: true });
  return base;
}

export function defaultStateDir() {
  const base =
    process.env.UNKERNEL_CROSS_STATE ||
    path.join(defaultCacheDir(), "state");
  mkdirSync(base, { recursive: true });
  return base;
}

export function defaultDataDisk(distro) {
  const dir = path.join(defaultStateDir(), "disks");
  mkdirSync(dir, { recursive: true });
  return path.join(dir, `${distro}.img`);
}

export function normalizeDistro(input) {
  const raw = (input || "debian").trim().toLowerCase();
  if (raw === "debian" || raw.startsWith("debian:") || raw.startsWith("ubuntu:") || raw.includes("debian")) {
    return "debian";
  }
  if (raw === "alpine" || raw.startsWith("alpine:") || raw.includes("alpine")) {
    return "alpine";
  }
  if (raw === "scratch") {
    return "scratch";
  }
  throw new Error(
    `unsupported base distro "${input}": unkernel-cross supports debian (Debian 13 arm64), alpine (Alpine 3.24 arm64), or scratch`,
  );
}

export function defaultCpus() {
  const host = os.cpus().length;
  // unkernel SMP sweet spot is 2-4 CPUs (up to half host threads, capped at 4)
  return Math.max(1, Math.min(4, Math.floor(host / 2) || 1));
}

/** A positive integer from the variable `name`, else `fallback`. A value
 * that is not one is an error that names the variable: a limit that the
 * caller set is never dropped in silence. */
function positiveInt(name, fallback) {
  const raw = process.env[name];
  if (raw === undefined || raw === "") return fallback;
  const n = Number(raw);
  if (!Number.isInteger(n) || n <= 0) {
    throw new Error(`${name}=${JSON.stringify(raw)} is not a positive integer`);
  }
  return n;
}

/** The vCPUs of the VM: UNKERNEL_OCI_CPUS, else at most 2. */
export function ociCpus() {
  return positiveInt("UNKERNEL_OCI_CPUS", Math.min(2, defaultCpus()));
}

/** The memory of the VM in MiB: UNKERNEL_OCI_MEM, else 2048. */
export function ociMemMiB() {
  return positiveInt("UNKERNEL_OCI_MEM", 2048);
}

/** Guest ASLR of the VM: UNKERNEL_OCI_ASLR, else off.
 *
 * Off (the default) writes 0 to the guest's
 * /proc/sys/kernel/randomize_va_space at boot, as `norandmaps` does: the
 * shell, make, as, ld, ld.so and every shared library then map at the same
 * guest addresses in each process, and kwemu reuses their decoded blocks
 * and compiled code from process to process (a C build in the guest: 6 to
 * 40 % less time, measured). It changes guest-virtual addresses only: the
 * boundary of the VM (WebAssembly in node) and the host's own ASLR stay as
 * they are. "1" or "on" keeps the kernel default (2, full ASLR) for a
 * payload that serves untrusted input and wants the mitigation. Any other
 * value is an error that names the variable. */
export function ociAslr() {
  const raw = process.env.UNKERNEL_OCI_ASLR;
  if (raw === undefined || raw === "" || raw === "0" || raw === "off") return false;
  if (raw === "1" || raw === "on") return true;
  throw new Error(`UNKERNEL_OCI_ASLR=${JSON.stringify(raw)} is not 0, off, 1 or on`);
}
