// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
// Container execution supervisor for unkernel-oci.
//
// Supports two invocation modes:
//   1. Direct foreground `run` mode (called by `unkernel-oci run` and PodUtils/podvm's runsc tier).
//   2. Detached `podman`/`conmon` lifecycle mode: spawned by `unkernel-oci create`
//      inheriting conmon's stdin/stdout/stderr pipes, waits for `start` signal,
//      executes the container via the warm unkernel-oci daemon (or direct VM
//      fallback when UNKERNEL_OCI_NO_DAEMON=1), forwards signals, and exits
//      with the container's exact exit code.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import {
  defaultCacheDir,
  ociAslr,
  ociCpus,
  ociDistroPath,
  ociKwCache,
  ociMemMiB,
} from "./config.mjs";
import {
  collectBindMounts,
  detectBundleArch,
  filterLoopbackProxyEnv,
  resolveRootfs,
  runViaDaemon,
  shQuote,
} from "./daemon.mjs";

function readJson(p) {
  return JSON.parse(readFileSync(p, "utf8"));
}

function writeJsonSyncAtomic(p, obj) {
  writeFileSync(p, JSON.stringify(obj, null, 2) + "\n");
}

function markStateRunning(stateFile) {
  if (stateFile && existsSync(stateFile)) {
    const st = readJson(stateFile);
    st.status = "running";
    writeJsonSyncAtomic(stateFile, st);
  }
}

/**
 * Execute an OCI bundle directly inside a fresh unkernel Linux 7.3+ aarch64 VM
 * (used when UNKERNEL_OCI_NO_DAEMON=1 or if the warm daemon cannot be reached).
 */
async function executeAarch64Direct({
  spec,
  rootfs,
  stateFile,
  id,
  cpus,
  memoryMiB,
  offline,
  onRunning,
  registerSignalForwarder,
}) {
  const procSpec = spec.process || {};
  const args = Array.isArray(procSpec.args) && procSpec.args.length ? procSpec.args : ["/bin/sh"];
  const cwd = procSpec.cwd || "/";
  const hostname = spec.hostname || id.slice(0, 12);
  const readOnlyRoot = Boolean(spec.root?.readonly);

  const { envList, specLoopbackProxy } = filterLoopbackProxyEnv(procSpec.env);
  const { dirMounts, fileCopies } = collectBindMounts(spec);

  const mounts = {
    "/ctr-root": { host: rootfs, readOnly: readOnlyRoot },
  };
  for (const dm of dirMounts) {
    mounts[`/ctr-m${dm.idx}`] = { host: dm.hostPath, readOnly: dm.readOnly };
  }

  const { UnkernelSession } = await import("./vm.mjs");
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
    proxy: specLoopbackProxy || undefined,
    mounts,
    log: () => {},
  });

  let guestProc = null;
  let exitCode = 1;

  try {
    const setupLines = [
      "set -e",
      "mkdir -p /run/ctr/root /run/ctr/upper /run/ctr/work",
    ];
    if (readOnlyRoot) {
      setupLines.push(
        "mount -t overlay overlay -o lowerdir=/ctr-root,upperdir=/run/ctr/upper,workdir=/run/ctr/work /run/ctr/root",
      );
    } else {
      setupLines.push("mount --bind /ctr-root /run/ctr/root");
    }

    setupLines.push(
      "mkdir -p /run/ctr/root/proc /run/ctr/root/sys /run/ctr/root/dev /run/ctr/root/dev/pts /run/ctr/root/dev/shm /run/ctr/root/etc",
      "mount -t proc proc /run/ctr/root/proc",
      "mount -t sysfs sysfs /run/ctr/root/sys 2>/dev/null || true",
      "mount --bind /dev /run/ctr/root/dev",
      "mount --bind /dev/pts /run/ctr/root/dev/pts 2>/dev/null || true",
      "mount --bind /dev/shm /run/ctr/root/dev/shm 2>/dev/null || true",
      "cp /etc/resolv.conf /run/ctr/root/etc/resolv.conf 2>/dev/null || true",
      `hostname ${shQuote(hostname)} 2>/dev/null || true`,
    );

    for (const dm of dirMounts) {
      const target = path.posix.join("/run/ctr/root", dm.dest.replace(/^\/+/, ""));
      setupLines.push(
        `mkdir -p ${shQuote(target)} && mount --bind ${shQuote(`/ctr-m${dm.idx}`)} ${shQuote(target)}`,
      );
    }

    for (const fc of fileCopies) {
      const target = path.posix.join("/run/ctr/root", fc.dest.replace(/^\/+/, ""));
      setupLines.push(
        `mkdir -p ${shQuote(path.posix.dirname(target))} && printf '%s' ${shQuote(fc.contentBase64)} | base64 -d > ${shQuote(target)} 2>/dev/null || true`,
      );
    }

    const envSetup = envList
      .map((entry) => {
        const eq = entry.indexOf("=");
        if (eq <= 0) return "";
        const k = entry.slice(0, eq);
        const v = entry.slice(eq + 1);
        if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(k)) return "";
        return `export ${k}=${shQuote(v)}`;
      })
      .filter(Boolean)
      .join("\n");

    const hasPath = envList.some((e) => e.startsWith("PATH="));
    const defaultPath = hasPath
      ? ""
      : 'export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"';

    const execArgsQuoted = args.map(shQuote).join(" ");
    const launcherBody = `#!/bin/sh
${defaultPath}
${envSetup}
cd ${shQuote(cwd)} 2>/dev/null || cd /
exec ${execArgsQuoted}
`;

    setupLines.push(
      `cat > /run/ctr/root/.unkernel-oci-entry.sh <<'UNKERNEL_OCI_EOF'\n${launcherBody}UNKERNEL_OCI_EOF`,
      "chmod 0755 /run/ctr/root/.unkernel-oci-entry.sh",
    );

    const prep = await session.sh(setupLines.join("\n"), { timeoutMs: 60_000 });
    if (prep.exitCode !== 0) {
      throw new Error(`guest rootfs preparation failed: ${prep.stderr}`);
    }

    guestProc = await session.vm.spawn(
      "chroot",
      ["/run/ctr/root", "/.unkernel-oci-entry.sh"],
      { pty: false, user: "root", timeout: 60_000 },
    );

    markStateRunning(stateFile);
    onRunning();

    registerSignalForwarder((sig) => {
      try {
        guestProc?.kill(sig);
      } catch {}
    });

    const outDone = guestProc.stdout.pipeTo(
      new WritableStream({ write: (b) => process.stdout.write(b) }),
    );
    const errDone = guestProc.stderr.pipeTo(
      new WritableStream({ write: (b) => process.stderr.write(b) }),
    );

    let stdinClosed = false;
    const stdinWriter = guestProc.stdin.getWriter();
    const onStdinData = (chunk) => {
      if (!stdinClosed) {
        stdinWriter.write(new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength)).catch(() => {});
      }
    };
    const onStdinEnd = () => {
      if (!stdinClosed) {
        stdinClosed = true;
        stdinWriter.close().catch(() => {});
      }
    };
    process.stdin.on("data", onStdinData);
    process.stdin.on("end", onStdinEnd);
    process.stdin.on("error", onStdinEnd);
    process.stdin.resume();

    const end = await guestProc.ended;
    process.stdin.off("data", onStdinData);
    process.stdin.off("end", onStdinEnd);
    process.stdin.pause();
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

    await session
      .sh("rm -f /run/ctr/root/.unkernel-oci-entry.sh 2>/dev/null || true", { timeoutMs: 10_000 })
      .catch(() => {});
  } finally {
    await session
      .sh(
        "awk '{print $2}' /proc/mounts | grep '^/run/ctr/root' | sort -r | while read m; do umount \"$m\" 2>/dev/null || umount -l \"$m\" 2>/dev/null || true; done",
        { timeoutMs: 10_000 },
      )
      .catch(() => {});
    await session.close();
  }

  return exitCode;
}

/**
 * Execute an OCI bundle.
 * - riscv64 / loongarch64: auto-detected via ELF headers and executed single-layer
 *   on the host via rootless unshare + chroot + qemu-<arch>-static.
 * - aarch64: connects to the warm unkernel-oci daemon (auto-spawning it if needed)
 *   for sub-second container startup, falling back to direct VM boot if daemon
 *   fails or UNKERNEL_OCI_NO_DAEMON=1.
 */
export async function executeOciBundle({
  bundleDir,
  stateFile = null,
  id = "ctr",
  cpus = ociCpus(),
  memoryMiB = ociMemMiB(),
  offline = process.env.UNKERNEL_OCI_OFFLINE === "1",
  onRunning = () => {},
  registerSignalForwarder = () => {},
}) {
  const cfgPath = path.join(bundleDir, "config.json");
  if (!existsSync(cfgPath)) {
    throw new Error(`OCI config.json not found in bundle ${bundleDir}`);
  }
  const spec = readJson(cfgPath);
  const rootfs = resolveRootfs(bundleDir, spec);
  if (!existsSync(rootfs)) {
    throw new Error(`OCI rootfs not found: ${rootfs}`);
  }

  // podvm: unkernel runs aarch64 only. Each other machine is refused by
  // name; podvm serves riscv64 and loong64 with qemu-user on the host.
  const arch = detectBundleArch(rootfs, spec.process?.args, spec.process?.env);
  if (arch !== "aarch64") {
    throw new Error(
      `the payload is ${arch || "no ELF file that unkernel-oci could read"}, and unkernel runs aarch64 payloads only`,
    );
  }

  // A bad UNKERNEL_OCI_ASLR, UNKERNEL_OCI_KWCACHE or UNKERNEL_OCI_DISTRO
  // fails here once, with its own line, before the daemon is tried (it
  // would read as "daemon unavailable").
  ociAslr();
  ociKwCache();
  ociDistroPath();

  // aarch64: prefer warm daemon unless explicitly disabled
  if (process.env.UNKERNEL_OCI_NO_DAEMON !== "1") {
    let startedOnDaemon = false;
    try {
      return await runViaDaemon({
        id,
        bundleDir,
        onRunning: () => {
          startedOnDaemon = true;
          markStateRunning(stateFile);
          onRunning();
        },
        registerSignalForwarder,
      });
    } catch (err) {
      if (startedOnDaemon) throw err;
      // Daemon unavailable before container started: fall back cleanly to direct VM boot
      process.stderr.write(
        `unkernel-oci: warm daemon unavailable (${err.message}), falling back to direct VM boot\n`,
      );
    }
  }

  return await executeAarch64Direct({
    spec,
    rootfs,
    stateFile,
    id,
    cpus,
    memoryMiB,
    offline,
    onRunning,
    registerSignalForwarder,
  });
}

/**
 * Detached supervisor entry point (spawned by `unkernel-oci create` for podman/conmon).
 * Args: supervisor.mjs <stateDir> <id> <bundleDir>
 */
async function runDetachedSupervisor() {
  const [stateDir, id, bundleDir] = process.argv.slice(2);
  if (!stateDir || !id || !bundleDir) {
    process.stderr.write("supervisor: missing args\n");
    process.exit(1);
  }
  const ctrDir = path.join(stateDir, id);
  const stateFile = path.join(ctrDir, "state.json");
  const readyFile = path.join(ctrDir, "ready");
  const startFile = path.join(ctrDir, "start");
  const startedFile = path.join(ctrDir, "started");
  const killFile = path.join(ctrDir, "kill-signal");

  mkdirSync(ctrDir, { recursive: true });
  writeFileSync(readyFile, String(process.pid) + "\n");

  let forwardSignal = null;
  let aborted = false;

  await new Promise((resolve) => {
    const check = () => {
      if (existsSync(startFile)) {
        clearInterval(iv);
        process.off("SIGUSR1", onStart);
        process.off("SIGTERM", onEarlyKill);
        resolve();
      }
    };
    const onStart = () => {
      clearInterval(iv);
      process.off("SIGTERM", onEarlyKill);
      resolve();
    };
    const onEarlyKill = () => {
      aborted = true;
      clearInterval(iv);
      process.off("SIGUSR1", onStart);
      resolve();
    };
    process.on("SIGUSR1", onStart);
    process.on("SIGTERM", onEarlyKill);
    const iv = setInterval(check, 20);
    check();
  });

  if (aborted) {
    if (existsSync(stateFile)) {
      const st = readJson(stateFile);
      st.status = "stopped";
      writeJsonSyncAtomic(stateFile, st);
    }
    process.exit(143);
  }

  const handleKillSignal = () => {
    let sig = "TERM";
    if (existsSync(killFile)) {
      sig = readFileSync(killFile, "utf8").trim() || "TERM";
    }
    if (forwardSignal) forwardSignal(sig);
    else process.exit(137);
  };
  process.on("SIGUSR2", handleKillSignal);
  process.on("SIGTERM", () => (forwardSignal ? forwardSignal("TERM") : process.exit(143)));
  process.on("SIGINT", () => (forwardSignal ? forwardSignal("INT") : process.exit(130)));

  let code = 1;
  try {
    code = await executeOciBundle({
      bundleDir,
      stateFile,
      id,
      onRunning: () => {
        writeFileSync(startedFile, "running\n");
      },
      registerSignalForwarder: (fn) => {
        forwardSignal = fn;
      },
    });
  } catch (err) {
    process.stderr.write(`unkernel-oci: ${err.message}\n`);
    writeFileSync(startedFile, `error: ${err.message}\n`);
    code = 1;
  } finally {
    if (existsSync(stateFile)) {
      try {
        const st = readJson(stateFile);
        st.status = "stopped";
        writeJsonSyncAtomic(stateFile, st);
      } catch {}
    }
    if (!existsSync(startedFile)) {
      writeFileSync(startedFile, `exit:${code}\n`);
    }
  }
  process.exit(code);
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  runDetachedSupervisor().catch((err) => {
    process.stderr.write(`unkernel-oci supervisor fatal: ${err.message}\n`);
    process.exit(1);
  });
}
