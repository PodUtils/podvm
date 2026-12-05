// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
// Persistent warm-VM daemon + multi-arch OCI bundle executor for unkernel-oci.
//
// Keeps one warm Alpine Linux 7.3+ unkernel VM alive over a Unix domain socket
// so aarch64 containers start in sub-second time via dynamic 9p mounts +
// per-container mount/UTS namespaces (`unshare`).
//
// podvm: each payload that is not aarch64 is refused by name (podvm serves
// riscv64 and loong64 with qemu-user on the host). One daemon for each
// shape (memory, vCPUs, guest ASLR, kw.cache, kernel and distro image), so
// that a run gets the VM that it asked for.
import { spawn } from "node:child_process";
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  rmSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createHash } from "node:crypto";
import {
  customKernelPath,
  defaultCacheDir,
  ociAslr,
  ociCpus,
  ociDistroPath,
  ociKwCache,
  ociMemMiB,
} from "./config.mjs";
import { detectElfArch, resolveInRoot } from "./elf.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const DAEMON_PATH = path.join(HERE, "daemon.mjs");
const DEFAULT_PATH_ENV = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

export function shQuote(s) {
  return "'" + String(s).replace(/'/g, "'\\''") + "'";
}

/** podvm: the working directory `cwd` of the payload as a path in
 * `rootfs` with no symbolic link, so that the shell of the VM enters it
 * with no link that resolves against the root of the VM; "/" where it
 * cannot be read. A part that does not exist stays as it is. */
export function guestDir(rootfs, cwd) {
  try {
    const host = resolveInRoot(rootfs, cwd || "/");
    const rel = path.relative(rootfs, host);
    if (!rel.startsWith("..") && !path.isAbsolute(rel)) {
      return "/" + rel.split(path.sep).join("/");
    }
  } catch {}
  return "/";
}

/** podvm: the environment of the payload, as `env -i` takes it: each
 * entry with a usable name, PATH and HOME added where the image and -e
 * give none (as docker gives them), no variable of the VM. */
export function payloadEnv(envList) {
  const vars = (Array.isArray(envList) ? envList : []).filter((entry) => {
    const eq = entry.indexOf("=");
    return eq > 0 && /^[A-Za-z_][A-Za-z0-9_]*$/.test(entry.slice(0, eq));
  });
  if (!vars.some((e) => e.startsWith("PATH="))) vars.push(`PATH=${DEFAULT_PATH_ENV}`);
  if (!vars.some((e) => e.startsWith("HOME="))) vars.push("HOME=/root");
  return vars;
}

/** podvm: the tmpfs mounts of the OCI spec, other than /dev, as shell
 * lines of the VM that mount each one under `runRoot` (podvm T-2256: the
 * 9p root makes no FIFO and no socket node, so podvm asks for a tmpfs on
 * /tmp). The lines come before the volumes, so a volume under a tmpfs goes
 * on it. A destination that is not absolute or that has "..", and an
 * option that is not in the list below, are an error: the runner does not
 * guess. A mount with the option x-podvm.optional that the VM refuses
 * prints one line and the run goes on; each other refusal ends the run. */
export function tmpfsLines(spec, runRoot) {
  const mounts = Array.isArray(spec?.mounts) ? spec.mounts : [];
  const lines = [];
  for (const m of mounts) {
    if (m?.type !== "tmpfs") continue;
    const dest = m.destination;
    if (dest === "/dev" || dest === "/proc" || dest === "/sys") continue;
    if (typeof dest !== "string" || !dest.startsWith("/") || dest.split("/").includes("..")) {
      throw new Error(`the tmpfs mount ${JSON.stringify(dest)} is not an absolute path with no ".."`);
    }
    const opts = Array.isArray(m.options) ? m.options : [];
    const optional = opts.includes("x-podvm.optional");
    const kernelOpts = opts.filter((o) => o !== "x-podvm.optional");
    for (const o of kernelOpts) {
      if (!/^(nosuid|nodev|noexec|ro|rw|mode=[0-7]{3,4}|size=[0-9]+[kmg%]?)$/.test(String(o))) {
        throw new Error(`the tmpfs mount ${dest} has the option ${JSON.stringify(o)}, which unkernel-oci does not take`);
      }
    }
    const target = shQuote(path.posix.join(runRoot, dest.replace(/^\/+/, "")));
    const mount = `{ [ ! -L ${target} ] || { echo ${shQuote(`${dest} is a symbolic link`)}; false; }; } && mkdir -p ${target} 2>&1 && mount -t tmpfs ${kernelOpts.length ? `-o ${shQuote(kernelOpts.join(","))} ` : ""}tmpfs ${target} 2>&1`;
    if (optional) {
      const said = shQuote(`unkernel-oci: no tmpfs on ${dest}, it stays on the root of the image: `);
      lines.push(`if ! e=$(${mount}); then printf '%s%s\\n' ${said} "$(printf '%s' "$e" | head -n 1)" >&2; fi`);
    } else {
      lines.push(mount);
    }
  }
  return lines;
}

/** podvm: the shell lines of the VM that make the root of the container
 * in `runRoot` (shared by the warm daemon and the direct VM). `lower` is
 * the 9p mount of the image; `dirMountPath(idx)` is the 9p mount of the
 * volume `idx`; `runDir` holds the upper layer of a read-only root.
 *
 * With `readOnly` (docker's `--read-only`, podvm T-2258) the image mount
 * of the VM is read-only, so an overlay with an upper layer in the VM
 * gives the setup a place for its mount points and for the file volumes.
 * After the last mount, the lines make the mount of the root read-only
 * (a bind remount: the tmpfs mounts, the volumes, /proc and /dev under it
 * keep their own flags) and check it with a write. Where the VM does not
 * make the root read-only, the run ends with 125 and one line: the
 * payload never runs on a writable root that it asked to be read-only. */
export function rootLines({
  spec,
  rootfs,
  runRoot,
  runDir,
  lower,
  dirMountPath,
  dirMounts,
  fileCopies,
  hostname,
  cwd,
}) {
  const readOnly = Boolean(spec?.root?.readonly);
  const q = (p) => shQuote(p);
  const under = (dest) => path.posix.join(runRoot, String(dest).replace(/^\/+/, ""));
  const lines = [
    "set -e",
    `mkdir -p ${q(runRoot)} ${q(`${runDir}/upper`)} ${q(`${runDir}/work`)}`,
    readOnly
      ? `mount -t overlay overlay -o lowerdir=${q(lower)},upperdir=${q(`${runDir}/upper`)},workdir=${q(`${runDir}/work`)} ${q(runRoot)}`
      : `mount --bind ${q(lower)} ${q(runRoot)}`,
    `mkdir -p ${q(`${runRoot}/proc`)} ${q(`${runRoot}/sys`)} ${q(`${runRoot}/dev`)} ${q(`${runRoot}/dev/pts`)} ${q(`${runRoot}/dev/shm`)} ${q(`${runRoot}/etc`)}`,
    `mount -t proc proc ${q(`${runRoot}/proc`)}`,
    `mount -t sysfs sysfs ${q(`${runRoot}/sys`)} 2>/dev/null || true`,
    `mount --bind /dev ${q(`${runRoot}/dev`)}`,
    `mount --bind /dev/pts ${q(`${runRoot}/dev/pts`)} 2>/dev/null || true`,
    `mount --bind /dev/shm ${q(`${runRoot}/dev/shm`)} 2>/dev/null || true`,
    `cp /etc/resolv.conf ${q(`${runRoot}/etc/resolv.conf`)} 2>/dev/null || true`,
    `hostname ${q(hostname)} 2>/dev/null || true`,
    ...tmpfsLines(spec, runRoot),
  ];
  for (const dm of dirMounts) {
    const target = q(under(dm.dest));
    lines.push(`mkdir -p ${target} && mount --bind ${q(dirMountPath(dm.idx))} ${target}`);
  }
  for (const fc of fileCopies) {
    const target = under(fc.dest);
    lines.push(
      `mkdir -p ${q(path.posix.dirname(target))} && printf '%s' ${q(fc.contentBase64)} | base64 -d > ${q(target)} 2>/dev/null || true`,
    );
  }
  if (readOnly) {
    // The working directory is made before the seal, as docker makes it.
    const at = q(path.posix.join(runRoot, guestDir(rootfs, cwd)));
    const probe = q(`${runRoot}/.unkernel-oci-ro-${createHash("sha256").update(`${runDir}\0${process.pid}\0${Date.now()}\0${Math.random()}`).digest("hex").slice(0, 16)}`);
    const said = shQuote("unkernel-oci: --read-only: the VM did not make the root read-only, so the payload does not run: ");
    lines.push(
      `mkdir -p ${at} 2>/dev/null || true`,
      `if ! e=$(mount -o remount,ro,bind ${q(runRoot)} 2>&1); then printf '%s%s\n' ${said} "$(printf '%s' "$e" | head -n 1)" >&2; exit 125; fi`,
      `if ( : > ${probe} ) 2>/dev/null; then rm -f ${probe}; printf '%s%s\n' ${said} 'a write to the root still works' >&2; exit 125; fi`,
    );
  }
  return lines;
}

/** podvm: the shell lines of the VM that start the payload in `runRoot`
 * with no program of the image (TODO/enter.md T-2119): the shell of the
 * VM enters the working directory, then busybox `nsenter --root` of the VM
 * changes the root, keeps that directory, and execs the payload with its
 * own environment alone. An image with no /bin/sh runs. Each step is an
 * exec: the process that gets a signal is the payload. */
export function payloadLines({ rootfs, runRoot, args, cwd, envList }) {
  const at = path.posix.join(runRoot, guestDir(rootfs, cwd));
  return [
    `n=$(command -v nsenter) || { echo "unkernel-oci: the VM has no nsenter" >&2; exit 125; }`,
    `mkdir -p ${shQuote(at)} 2>/dev/null || true`,
    `cd ${shQuote(at)} 2>/dev/null || cd ${shQuote(runRoot)}`,
    `exec env -i ${payloadEnv(envList).map(shQuote).join(" ")} "$n" -F --root=${shQuote(runRoot)} -- ${args.map(shQuote).join(" ")}`,
  ];
}

/** A directory of this user only: made 0700, or refused where another
 * user owns it or it is a link (a name in /tmp that another user made). */
export function privateDir(dir) {
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  let st = lstatSync(dir);
  const uid = process.getuid?.();
  const mine = st.isDirectory() && (uid === undefined || st.uid === uid);
  // A directory of this user that an older runner made with the umask
  // (0755): narrow it, as nobody else can own its contents.
  if (mine && (st.mode & 0o077) !== 0) {
    chmodSync(dir, 0o700);
    st = lstatSync(dir);
  }
  if (!mine || (st.mode & 0o077) !== 0) {
    throw new Error(`${dir} is not a directory of this user with mode 0700; unkernel-oci does not use it`);
  }
  return dir;
}

/** The kernel and the distro image of the VM as 8 hex digits of a SHA-256
 * of their paths: a VM of another kernel or image never serves a run. */
export function bootKey(kernelPath = customKernelPath(), distroPath = ociDistroPath()) {
  return createHash("sha256")
    .update(`${kernelPath ?? "bundled"}\0${distroPath ?? "fetched"}`)
    .digest("hex")
    .slice(0, 8);
}

export function defaultDaemonSockPath(
  memoryMiB = ociMemMiB(),
  cpus = ociCpus(),
  aslr = ociAslr(),
  kwCache = ociKwCache(),
  boot = bootKey(),
) {
  if (process.env.UNKERNEL_OCI_DAEMON_SOCK) {
    return path.resolve(process.env.UNKERNEL_OCI_DAEMON_SOCK);
  }
  const uid = process.env._CONTAINERS_ROOTLESS_UID || String(process.getuid?.() ?? 0);
  const xdg = process.env.XDG_RUNTIME_DIR;
  // Rootless podman overrides XDG_RUNTIME_DIR to /tmp/storage-run-<uid> and TMPDIR to /var/tmp;
  // ignore that synthetic override so podman, podvm, and `unkernel-oci daemon` share one daemon.
  const base =
    xdg && !xdg.startsWith("/tmp/storage-run-")
      ? xdg
      : privateDir(path.join("/tmp", `unkernel-oci-${uid}`));
  const dir = privateDir(path.join(base, "unkernel-oci"));
  // Guest ASLR is part of the shape: a VM booted with it off never serves a
  // run that asked for it on, and the reverse. The same for kw.cache and for
  // the kernel and the distro image (bootKey).
  return path.join(
    dir,
    `daemon-${memoryMiB}m-${cpus}c-aslr${aslr ? 1 : 0}-kc${kwCache ?? "0"}-${boot}.sock`,
  );
}

export function daemonPidPath(sockPath = defaultDaemonSockPath()) {
  return sockPath.replace(/\.sock$/, "") + ".pid";
}

export function resolveRootfs(bundleDir, spec) {
  const raw = spec?.root?.path || "rootfs";
  return path.isAbsolute(raw) ? raw : path.resolve(bundleDir, raw);
}

/** Collect host bind mounts from OCI config.json, separating directories vs single files. */
export function collectBindMounts(spec) {
  const dirMounts = [];
  const fileCopies = [];
  const mounts = Array.isArray(spec?.mounts) ? spec.mounts : [];
  let idx = 0;

  for (const m of mounts) {
    const dest = m?.destination;
    const src = m?.source;
    const type = m?.type || "";
    const opts = Array.isArray(m?.options) ? m.options : [];
    const isBind = type === "bind" || opts.includes("bind") || opts.includes("rbind");
    if (!isBind || !dest || !src) continue;
    if (
      dest === "/proc" ||
      dest === "/sys" ||
      dest === "/dev" ||
      dest.startsWith("/dev/") ||
      dest.startsWith("/sys/") ||
      dest.startsWith("/proc/")
    ) {
      continue;
    }
    // Always use guest/VM resolv.conf so DNS works cleanly
    if (dest === "/etc/resolv.conf") continue;
    let st;
    try {
      st = statSync(src);
    } catch (e) {
      throw new Error(`the volume ${src}:${dest}: ${e.message}`);
    }
    const readOnly = opts.includes("ro");
    if (st.isDirectory()) {
      dirMounts.push({ idx: idx++, hostPath: src, dest, readOnly });
    } else if (st.isFile()) {
      // A file goes in as a copy: a write of the payload does not reach the
      // host. The limit is a refusal, never a file left out in silence.
      if (st.size > 2 * 1024 * 1024) {
        throw new Error(`the volume ${src}:${dest} is a file of ${st.size} bytes; unkernel-oci copies a file of at most 2 MiB`);
      }
      fileCopies.push({ dest, contentBase64: readFileSync(src).toString("base64") });
    } else {
      throw new Error(`the volume ${src}:${dest} is not a directory or a regular file`);
    }
  }
  return { dirMounts, fileCopies };
}

/**
 * Strip host loopback HTTP(S)_PROXY from container env so guest tools inside
 * the VM use unkernel's transparent host-side proxyBackend instead of failing
 * on guest 127.0.0.1 and never expose host proxy credentials to the guest.
 */
export function filterLoopbackProxyEnv(rawEnvList) {
  let specLoopbackProxy = null;
  const envList = [];
  for (const entry of Array.isArray(rawEnvList) ? rawEnvList : []) {
    const eq = entry.indexOf("=");
    if (eq <= 0) continue;
    const k = entry.slice(0, eq);
    const v = entry.slice(eq + 1);
    if (/^(https?_proxy)$/i.test(k)) {
      try {
        const u = new URL(v);
        const h = u.hostname.replace(/^\[|\]$/g, "");
        if (h === "127.0.0.1" || h === "localhost" || h === "::1") {
          if (!specLoopbackProxy) specLoopbackProxy = v;
          continue;
        }
      } catch {
        // non-URL value, pass through
      }
    }
    envList.push(entry);
  }
  return { envList, specLoopbackProxy };
}

/** Resolve a command name (absolute or via PATH) to a guest path inside rootfs. */
export function resolveCommandInRootfs(rootfs, cmd, envList) {
  if (!cmd) return null;
  if (cmd.includes("/")) {
    try {
      const hostPath = resolveInRoot(rootfs, cmd);
      if (existsSync(hostPath)) return { guestPath: cmd, hostPath };
    } catch {}
    return null;
  }
  const pathEntry = (Array.isArray(envList) ? envList : []).find((e) => e.startsWith("PATH="));
  const pathDirs = (pathEntry ? pathEntry.slice(5) : DEFAULT_PATH_ENV).split(":").filter(Boolean);
  for (const dir of pathDirs) {
    const guestCandidate = path.posix.join(dir, cmd);
    try {
      const hostCandidate = resolveInRoot(rootfs, guestCandidate);
      if (existsSync(hostCandidate)) {
        const st = statSync(hostCandidate);
        if (st.isFile()) return { guestPath: guestCandidate, hostPath: hostCandidate };
      }
    } catch {}
  }
  return null;
}

/**
 * Auto-detect container ELF architecture by inspecting process.args[0] and
 * standard binaries inside rootfs via `detectElfArch` and `resolveInRoot`.
 */
export function detectBundleArch(rootfs, procArgs = [], envList = []) {
  const candidates = [];
  if (Array.isArray(procArgs) && procArgs.length > 0) {
    const resolved = resolveCommandInRootfs(rootfs, procArgs[0], envList);
    if (resolved) candidates.push(resolved.hostPath);
  }
  for (const rel of ["/bin/sh", "/bin/busybox", "/usr/bin/env", "/bin/uname", "/usr/bin/uname"]) {
    try {
      const hostPath = resolveInRoot(rootfs, rel);
      if (existsSync(hostPath)) candidates.push(hostPath);
    } catch {}
  }
  for (const c of candidates) {
    const arch = detectElfArch(c);
    if (arch) return arch;
  }
  return null;
}

function sanitizeId(id) {
  return String(id || "ctr")
    .replace(/[^A-Za-z0-9_.-]/g, "_")
    .slice(0, 32);
}

// ---------------------------------------------------------------------------
// NDJSON framing helpers
// ---------------------------------------------------------------------------

function sendJson(socket, obj) {
  if (!socket.destroyed && socket.writable) {
    socket.write(JSON.stringify(obj) + "\n");
  }
}

function attachNdjsonReader(socket, onMessage) {
  let buf = "";
  socket.setEncoding("utf8");
  socket.on("data", (chunk) => {
    buf += chunk;
    while (true) {
      const nl = buf.indexOf("\n");
      if (nl === -1) break;
      const line = buf.slice(0, nl).trim();
      buf = buf.slice(nl + 1);
      if (!line) continue;
      let msg;
      try {
        msg = JSON.parse(line);
      } catch {
        continue;
      }
      onMessage(msg);
    }
  });
}

// ---------------------------------------------------------------------------
// Daemon client helpers (used by supervisor.mjs & runtime.mjs)
// ---------------------------------------------------------------------------

export function pingDaemon(sockPath = defaultDaemonSockPath(), timeoutMs = 2000) {
  return new Promise((resolve) => {
    if (!existsSync(sockPath)) return resolve(null);
    let done = false;
    const finish = (val) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      try {
        sock.destroy();
      } catch {}
      resolve(val);
    };
    const sock = net.createConnection(sockPath);
    const timer = setTimeout(() => finish(null), timeoutMs);
    sock.on("error", () => finish(null));
    sock.on("connect", () => {
      sendJson(sock, { type: "ping" });
    });
    attachNdjsonReader(sock, (msg) => {
      if (msg.type === "pong") finish(msg);
    });
  });
}

export function stopDaemon(sockPath = defaultDaemonSockPath(), timeoutMs = 15_000) {
  return new Promise((resolve) => {
    if (!existsSync(sockPath)) return resolve({ stopped: false, reason: "not running" });
    let done = false;
    const finish = (val) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      try {
        sock.destroy();
      } catch {}
      resolve(val);
    };
    const sock = net.createConnection(sockPath);
    const timer = setTimeout(() => finish({ stopped: false, reason: "timeout" }), timeoutMs);
    sock.on("error", (err) => finish({ stopped: false, reason: err.message }));
    sock.on("connect", () => {
      sendJson(sock, { type: "shutdown" });
    });
    attachNdjsonReader(sock, (msg) => {
      if (msg.type === "ok") finish({ stopped: true });
    });
  });
}

export async function ensureDaemonRunning(sockPath = defaultDaemonSockPath(), timeoutMs = 120_000) {
  const existing = await pingDaemon(sockPath, 1000);
  if (existing) return existing;

  mkdirSync(path.dirname(sockPath), { recursive: true });
  const nodeFlags =
    typeof WebAssembly.Suspending === "function" &&
    !process.execArgv.includes("--experimental-wasm-jspi")
      ? process.execArgv
      : [...new Set([...process.execArgv, "--experimental-wasm-jspi"])];

  // The log of the daemon beside its socket: a daemon that fails says why.
  const logPath = sockPath.replace(/\.sock$/, "") + ".log";
  const logFd = openSync(logPath, "a", 0o600);
  const child = spawn(process.execPath, [...nodeFlags, DAEMON_PATH], {
    detached: true,
    stdio: ["ignore", logFd, logFd],
    env: {
      ...process.env,
      UNKERNEL_OCI_DAEMON_SOCK: sockPath,
    },
  });
  child.unref();
  let ended = null;
  child.on("exit", (code) => {
    ended = code;
  });

  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const pong = await pingDaemon(sockPath, 1000);
    if (pong) return pong;
    if (ended !== null && ended !== 0) {
      throw new Error(`the unkernel-oci daemon exited with ${ended} before it answered; see ${logPath}`);
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`timed out waiting ${timeoutMs}ms for unkernel-oci daemon on ${sockPath}; see ${logPath}`);
}

/**
 * Execute an OCI bundle through the warm daemon over Unix socket.
 * Streams stdin/stdout/stderr and forwards signals.
 */
export async function runViaDaemon({
  sockPath = defaultDaemonSockPath(),
  id,
  bundleDir,
  env = {},
  onRunning = () => {},
  registerSignalForwarder = () => {},
}) {
  await ensureDaemonRunning(sockPath);

  return await new Promise((resolve, reject) => {
    const sock = net.createConnection(sockPath);
    let settled = false;
    let stdinHooked = false;

    const onStdinData = (chunk) => {
      sendJson(sock, { type: "stdin", data: Buffer.from(chunk).toString("base64") });
    };
    const onStdinEnd = () => {
      sendJson(sock, { type: "stdin_eof" });
    };

    const cleanupStdin = () => {
      if (!stdinHooked) return;
      stdinHooked = false;
      process.stdin.off("data", onStdinData);
      process.stdin.off("end", onStdinEnd);
      process.stdin.off("error", onStdinEnd);
      process.stdin.pause();
    };

    const finish = (err, code) => {
      if (settled) return;
      settled = true;
      cleanupStdin();
      try {
        sock.end();
      } catch {}
      if (err) reject(err);
      else resolve(code);
    };

    sock.on("error", (err) => finish(err));
    sock.on("close", () => {
      if (!settled) finish(new Error("daemon closed connection before container exited"));
    });

    sock.on("connect", () => {
      registerSignalForwarder((sig) => {
        sendJson(sock, { type: "signal", sig });
      });
      sendJson(sock, { type: "run", id, bundleDir, env });
    });

    attachNdjsonReader(sock, (msg) => {
      if (msg.type === "started") {
        onRunning();
        stdinHooked = true;
        process.stdin.on("data", onStdinData);
        process.stdin.on("end", onStdinEnd);
        process.stdin.on("error", onStdinEnd);
        process.stdin.resume();
      } else if (msg.type === "stdout") {
        process.stdout.write(Buffer.from(msg.data, "base64"));
      } else if (msg.type === "stderr") {
        process.stderr.write(Buffer.from(msg.data, "base64"));
      } else if (msg.type === "exit") {
        finish(null, typeof msg.code === "number" ? msg.code : 1);
      } else if (msg.type === "error") {
        finish(new Error(msg.message || "daemon error"));
      }
    });
  });
}

// ---------------------------------------------------------------------------
// Daemon server process
// ---------------------------------------------------------------------------

async function startDaemonServer() {
  const sockPath = defaultDaemonSockPath();
  const pidPath = daemonPidPath(sockPath);
  const idleMs = Number(process.env.UNKERNEL_OCI_IDLE_MS || 300_000);
  const cpus = ociCpus();
  const memoryMiB = ociMemMiB();
  const offline = process.env.UNKERNEL_OCI_OFFLINE === "1";
  const hostProxy =
    process.env.UNKERNEL_OCI_PROXY ||
    process.env.HTTPS_PROXY ||
    process.env.https_proxy ||
    process.env.HTTP_PROXY ||
    process.env.http_proxy ||
    undefined;

  mkdirSync(path.dirname(sockPath), { recursive: true });

  // If another live daemon already owns this socket, exit cleanly.
  if (existsSync(sockPath)) {
    const alive = await pingDaemon(sockPath, 1000);
    if (alive) {
      process.exit(0);
    }
    try {
      unlinkSync(sockPath);
    } catch {}
  }

  const { UnkernelSession } = await import("./vm.mjs");
  const startedAt = Date.now();
  const session = await UnkernelSession.boot({
    distro: "alpine",
    distroPath: ociDistroPath(),
    cacheDir: defaultCacheDir(),
    cpus,
    memoryMiB,
    aslr: ociAslr(),
    kwCache: ociKwCache(),
    dataDisk: false,
    offline,
    proxy: hostProxy,
    log: () => {},
  });

  // Probe guest kernel release & unshare availability once at boot.
  const probe = await session.sh("uname -r; command -v unshare || true", { timeoutMs: 15_000 });
  const probeLines = probe.stdout.trim().split("\n");
  const kernelRelease = (probeLines[0] || "unknown").trim();
  const hasUnshare = Boolean((probeLines[1] || "").trim());

  let active = 0;
  let seq = 0;
  let idleTimer = null;
  let shuttingDown = false;
  let server = null;

  const scheduleIdleShutdown = () => {
    if (idleTimer) clearTimeout(idleTimer);
    if (active > 0 || idleMs <= 0 || shuttingDown) return;
    idleTimer = setTimeout(() => {
      shutdown("idle timeout").catch(() => process.exit(0));
    }, idleMs);
    idleTimer.unref?.();
  };

  const shutdown = async (_reason = "signal") => {
    if (shuttingDown) return;
    shuttingDown = true;
    if (idleTimer) clearTimeout(idleTimer);
    try {
      server?.close();
    } catch {}
    try {
      if (existsSync(sockPath)) unlinkSync(sockPath);
    } catch {}
    try {
      if (existsSync(pidPath)) unlinkSync(pidPath);
    } catch {}
    try {
      await session.close({ timeoutMs: 15_000 });
    } catch {}
    process.exit(0);
  };

  process.on("SIGTERM", () => shutdown("SIGTERM"));
  process.on("SIGINT", () => shutdown("SIGINT"));

  async function runAarch64Container(socket, { id, bundleDir, spec, rootfs }, onControls) {
    const cid = `${sanitizeId(id)}-${++seq}`;
    const procSpec = spec.process || {};
    const args = Array.isArray(procSpec.args) && procSpec.args.length ? procSpec.args : ["/bin/sh"];
    const cwd = procSpec.cwd || "/";
    const { envList } = filterLoopbackProxyEnv(procSpec.env);
    const hostname = spec.hostname || String(id || "ctr").slice(0, 12);
    const readOnlyRoot = Boolean(spec.root?.readonly);
    const { dirMounts, fileCopies } = collectBindMounts(spec);

    const dynamicMounts = [];
    const guestCtrDir = `/ctr/${cid}`;
    const guestRootMount = `${guestCtrDir}/root`;
    const runDir = `/run/ctr/${cid}`;
    const runRoot = `${runDir}/root`;
    let exitCode = null;

    try {
      const rootMount = await session.mount(guestRootMount, rootfs, { readOnly: readOnlyRoot });
      dynamicMounts.push(rootMount);

      for (const dm of dirMounts) {
        const m = await session.mount(`${guestCtrDir}/m${dm.idx}`, dm.hostPath, {
          readOnly: dm.readOnly,
        });
        dynamicMounts.push(m);
      }

      const setupLines = rootLines({
        spec,
        rootfs,
        runRoot,
        runDir,
        lower: guestRootMount,
        dirMountPath: (idx) => `${guestCtrDir}/m${idx}`,
        dirMounts,
        fileCopies,
        hostname,
        cwd,
      });

      setupLines.push(...payloadLines({ rootfs, runRoot, args, cwd, envList }));

      const script = setupLines.join("\n");
      const spawnFile = hasUnshare ? "unshare" : "/bin/sh";
      const spawnArgs = hasUnshare
        ? ["-m", "-u", "/bin/sh", "-c", script]
        : ["-c", script];

      const guestProc = await session.vm.spawn(spawnFile, spawnArgs, {
        pty: false,
        user: "root",
        timeout: 60_000,
      });

      let stdinClosed = false;
      const stdinWriter = guestProc.stdin.getWriter();

      onControls({
        writeStdin: (buf) => {
          if (!stdinClosed) {
            stdinWriter
              .write(new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength))
              .catch(() => {});
          }
        },
        closeStdin: () => {
          if (!stdinClosed) {
            stdinClosed = true;
            stdinWriter.close().catch(() => {});
          }
        },
        kill: (sig) => {
          try {
            guestProc.kill(sig);
          } catch {}
        },
      });

      sendJson(socket, { type: "started" });

      const outDone = guestProc.stdout.pipeTo(
        new WritableStream({
          write: (chunk) => {
            sendJson(socket, { type: "stdout", data: Buffer.from(chunk).toString("base64") });
          },
        }),
      );
      const errDone = guestProc.stderr.pipeTo(
        new WritableStream({
          write: (chunk) => {
            sendJson(socket, { type: "stderr", data: Buffer.from(chunk).toString("base64") });
          },
        }),
      );

      const end = await guestProc.ended;
      if (!stdinClosed) {
        stdinClosed = true;
        await stdinWriter.close().catch(() => {});
      }
      await Promise.allSettled([outDone, errDone]);

      exitCode =
        end.type === "exit"
          ? end.code
          : end.type === "signal"
            ? 128 + end.signal
            : 1;
    } finally {
      // Clean up mountpoints in guest (if !hasUnshare, unmount manually first)
      if (!hasUnshare) {
        await session
          .sh(
            `awk '{print $2}' /proc/mounts | grep '^${runRoot}' | sort -r | while read m; do umount "$m" 2>/dev/null || umount -l "$m" 2>/dev/null || true; done`,
            { timeoutMs: 10_000 },
          )
          .catch(() => {});
      }
      await session
        .sh(`rm -rf ${shQuote(runDir)} 2>/dev/null || true`, { timeoutMs: 10_000 })
        .catch(() => {});

      // Unmount all dynamic 9p mounts in reverse order before reporting exit so host rootfs has no busy handles
      for (let i = dynamicMounts.length - 1; i >= 0; i--) {
        await dynamicMounts[i].unmount({ timeout: 10_000 }).catch(() => {});
      }
      await session
        .sh(`rm -rf ${shQuote(guestCtrDir)} 2>/dev/null || true`, { timeoutMs: 10_000 })
        .catch(() => {});
    }
    if (exitCode !== null) {
      sendJson(socket, { type: "exit", code: exitCode });
    }
  }

  server = net.createServer((socket) => {
    let controls = null;
    let running = false;
    // podvm: a signal that comes before the payload process exists goes to
    // it as soon as it does, never lost.
    let pendingSig = null;

    socket.on("error", () => {});
    socket.on("close", () => {
      if (running && controls) {
        controls.closeStdin();
      }
    });

    attachNdjsonReader(socket, async (msg) => {
      if (msg.type === "ping") {
        sendJson(socket, {
          type: "pong",
          pid: process.pid,
          active,
          uptimeMs: Date.now() - startedAt,
          kernel: kernelRelease,
          aslr: session.info.aslr,
          kwCache: session.info.kwCache,
          cmdline: session.info.cmdline,
          kernelPath: session.info.kernelPath,
          distroPath: session.info.distroPath,
        });
        return;
      }
      if (msg.type === "shutdown") {
        sendJson(socket, { type: "ok" });
        setTimeout(() => shutdown("rpc").catch(() => process.exit(0)), 20);
        return;
      }
      if (msg.type === "stdin") {
        if (controls && typeof msg.data === "string") {
          controls.writeStdin(Buffer.from(msg.data, "base64"));
        }
        return;
      }
      if (msg.type === "stdin_eof") {
        if (controls) controls.closeStdin();
        return;
      }
      if (msg.type === "signal") {
        if (!msg.sig) return;
        if (controls) controls.kill(msg.sig);
        else pendingSig = msg.sig;
        return;
      }
      if (msg.type === "run") {
        if (running) return;
        running = true;
        active++;
        if (idleTimer) clearTimeout(idleTimer);

        try {
          const bundleDir = path.resolve(msg.bundleDir || ".");
          const cfgPath = path.join(bundleDir, "config.json");
          if (!existsSync(cfgPath)) {
            throw new Error(`OCI config.json not found in bundle ${bundleDir}`);
          }
          const spec = JSON.parse(readFileSync(cfgPath, "utf8"));
          const rootfs = resolveRootfs(bundleDir, spec);
          if (!existsSync(rootfs)) {
            throw new Error(`OCI rootfs not found: ${rootfs}`);
          }

          const arch = detectBundleArch(rootfs, spec.process?.args, spec.process?.env);
          if (arch !== "aarch64") {
            throw new Error(
              `the payload is ${arch || "no ELF file that unkernel-oci could read"}, and unkernel runs aarch64 payloads only`,
            );
          }
          await runAarch64Container(socket, { id: msg.id || "ctr", bundleDir, spec, rootfs }, (c) => {
            controls = c;
            if (pendingSig) {
              c.kill(pendingSig);
              pendingSig = null;
            }
          });
        } catch (err) {
          sendJson(socket, { type: "error", message: err?.message || String(err) });
        } finally {
          running = false;
          controls = null;
          active = Math.max(0, active - 1);
          scheduleIdleShutdown();
        }
      }
    });
  });

  server.on("error", async (err) => {
    if (err.code === "EADDRINUSE") {
      // Another daemon raced us and won the socket; shut down our VM cleanly.
      await session.close({ timeoutMs: 10_000 }).catch(() => {});
      process.exit(0);
    }
    await shutdown("server error");
  });

  server.listen(sockPath, () => {
    writeFileSync(pidPath, String(process.pid) + "\n");
    scheduleIdleShutdown();
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  startDaemonServer().catch((err) => {
    process.stderr.write(`unkernel-oci daemon fatal: ${err.message}\n`);
    process.exit(1);
  });
}
