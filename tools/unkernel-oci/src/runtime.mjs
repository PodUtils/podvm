// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
// OCI Runtime Specification CLI (`unkernel-oci`) backed by unkernel (Linux 7.3 WASM + kwemu JIT).
//
// Works with:
//   1. Podman: `podman run --rm --network=host --runtime=/path/to/unkernel-oci --platform=linux/arm64 <image> <cmd>`
//   2. PodUtils/podvm: `PODVM_RUNSC=/path/to/unkernel-oci podvm run --podvm-tier=runsc --platform=linux/arm64 <image> <cmd>`
//   3. Direct OCI bundle execution: `unkernel-oci run --bundle <dir> <id>`
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { VERSION } from "./config.mjs";
import { daemonPidPath, defaultDaemonSockPath, pingDaemon, privateDir, stopDaemon } from "./daemon.mjs";
import { executeOciBundle } from "./supervisor.mjs";

const OCI_VERSION = "1.0.2";
// podvm: the signals that podvm relays to the runner (its set of
// pod-enter's WAIT_FORWARDED), each sent on to the payload. A listener of
// SIGUSR1 also keeps node from starting its inspector.
const FORWARDED = ["HUP", "INT", "QUIT", "TERM", "USR1", "USR2", "ALRM", "PWR"];

/** 128 and the number of the signal `name` ("TERM"). */
function signalCode(name) {
  return 128 + (os.constants.signals[`SIG${name}`] || 15);
}
const HERE = path.dirname(fileURLToPath(import.meta.url));
const SUPERVISOR_PATH = path.join(HERE, "supervisor.mjs");

/** The state directory. With no XDG_RUNTIME_DIR, the name in the temporary
 * directory is made 0700, or refused where another user owns it or its mode
 * is wider: the warm daemon takes the same directory and refuses a wide one
 * (TODO/enter.md T-2259). */
function defaultRootDir() {
  const base = process.env.XDG_RUNTIME_DIR || privateDir(path.join(os.tmpdir(), `unkernel-oci-${process.getuid?.() ?? 0}`));
  const dir = path.join(base, "unkernel-oci");
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  return dir;
}

function isPidAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

async function waitForFile(filePath, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (existsSync(filePath)) return true;
    await new Promise((r) => setTimeout(r, 20));
  }
  return existsSync(filePath);
}

function parseGlobalAndSubcommand(argv) {
  const global = { root: null, log: null, logFormat: null };
  let i = 0;
  const takeVal = (flag, inlineVal) => {
    if (inlineVal !== undefined) return inlineVal;
    return argv[++i];
  };

  while (i < argv.length) {
    const a = argv[i];
    if (a === "--version" || a === "-v") return { global, sub: "version", rest: [] };
    if (a === "--help" || a === "-h") return { global, sub: "help", rest: [] };
    if (!a.startsWith("-")) break;

    const eq = a.indexOf("=");
    const key = eq === -1 ? a : a.slice(0, eq);
    const val = eq === -1 ? undefined : a.slice(eq + 1);

    if (key === "--root") {
      global.root = takeVal(key, val);
    } else if (key === "--log") {
      global.log = takeVal(key, val);
    } else if (key === "--log-format") {
      global.logFormat = takeVal(key, val);
    } else if (
      key === "--systemd-cgroup" ||
      key === "--debug" ||
      key === "--rootless" ||
      key === "--ignore-cgroups" ||
      key === "--directfs"
    ) {
      // boolean global flags from runc/crun/runsc/podvm: accepted
    } else if (
      key === "--network" ||
      key === "--platform" ||
      key === "--overlay2" ||
      key === "--debug-log" ||
      key === "--file-access" ||
      key === "--log-level"
    ) {
      // valued global flags from runsc/podvm/conmon: accepted
      takeVal(key, val);
    } else {
      // tolerate unknown global flags in --k=v form; if bare, skip
    }
    i++;
  }

  const sub = argv[i] || "help";
  const rest = argv.slice(i + 1);
  return { global, sub, rest };
}

function parseSubArgs(rest) {
  const flags = {};
  const positionals = [];
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (!a.startsWith("-")) {
      positionals.push(a);
      continue;
    }
    const eq = a.indexOf("=");
    const key = eq === -1 ? a : a.slice(0, eq);
    const val = eq === -1 ? undefined : a.slice(eq + 1);
    if (
      key === "--bundle" ||
      key === "-b" ||
      key === "--pid-file" ||
      key === "--console-socket" ||
      key === "--preserve-fds" ||
      key === "--process" ||
      key === "-p"
    ) {
      flags[key] = val !== undefined ? val : rest[++i];
    } else {
      flags[key] = val !== undefined ? val : true;
    }
  }
  return { flags, positionals };
}

function readState(rootDir, id) {
  const file = path.join(rootDir, id, "state.json");
  if (!existsSync(file)) return null;
  const st = JSON.parse(readFileSync(file, "utf8"));
  if ((st.status === "created" || st.status === "running") && !isPidAlive(st.pid)) {
    st.status = "stopped";
    writeFileSync(file, JSON.stringify(st, null, 2) + "\n");
  }
  return st;
}

async function cmdCreate(rootDir, rest) {
  const { flags, positionals } = parseSubArgs(rest);
  const id = positionals[0];
  if (!id) throw new Error("create requires container ID");
  const bundleDir = path.resolve(flags["--bundle"] || flags["-b"] || ".");
  const pidFile = flags["--pid-file"] ? path.resolve(flags["--pid-file"]) : null;
  const consoleSocket = flags["--console-socket"] || null;

  const cfgPath = path.join(bundleDir, "config.json");
  if (!existsSync(cfgPath)) throw new Error(`bundle config.json missing: ${cfgPath}`);
  const spec = JSON.parse(readFileSync(cfgPath, "utf8"));
  if (spec.process?.terminal || consoleSocket) {
    throw new Error(
      "terminal mode (-t / --console-socket) is not supported by unkernel-oci; run non-interactively (without -t)",
    );
  }

  const ctrDir = path.join(rootDir, id);
  if (existsSync(ctrDir)) {
    const existing = readState(rootDir, id);
    if (existing && existing.status !== "stopped") {
      throw new Error(`container ${id} already exists`);
    }
    rmSync(ctrDir, { recursive: true, force: true });
  }
  mkdirSync(ctrDir, { recursive: true });

  const stateFile = path.join(ctrDir, "state.json");
  const readyFile = path.join(ctrDir, "ready");
  const state = {
    ociVersion: OCI_VERSION,
    id,
    status: "created",
    pid: 0,
    bundle: bundleDir,
    annotations: spec.annotations || {},
  };
  writeFileSync(stateFile, JSON.stringify(state, null, 2) + "\n");

  // Spawn detached supervisor inheriting conmon's stdin/stdout/stderr pipes!
  const nodeFlags = typeof WebAssembly.Suspending === "function" && !process.execArgv.includes("--experimental-wasm-jspi")
    ? process.execArgv
    : [...new Set([...process.execArgv, "--experimental-wasm-jspi"])];

  const child = spawn(process.execPath, [...nodeFlags, SUPERVISOR_PATH, rootDir, id, bundleDir], {
    detached: true,
    stdio: ["inherit", "inherit", "inherit"],
    env: process.env,
  });
  child.unref();

  const ok = await waitForFile(readyFile, 10_000);
  if (!ok || !isPidAlive(child.pid)) {
    rmSync(ctrDir, { recursive: true, force: true });
    throw new Error(`supervisor failed to initialize for container ${id}`);
  }

  state.pid = child.pid;
  writeFileSync(stateFile, JSON.stringify(state, null, 2) + "\n");
  if (pidFile) {
    mkdirSync(path.dirname(pidFile), { recursive: true });
    writeFileSync(pidFile, String(child.pid));
  }
}

async function cmdStart(rootDir, rest) {
  const { positionals } = parseSubArgs(rest);
  const id = positionals[0];
  if (!id) throw new Error("start requires container ID");
  const st = readState(rootDir, id);
  if (!st) throw new Error(`container ${id} does not exist`);
  if (st.status !== "created") throw new Error(`container ${id} is in state ${st.status}, expected created`);
  if (!isPidAlive(st.pid)) throw new Error(`container ${id} supervisor pid ${st.pid} is not running`);

  const ctrDir = path.join(rootDir, id);
  writeFileSync(path.join(ctrDir, "start"), "1\n");
  try {
    process.kill(st.pid, "SIGUSR1");
  } catch (e) {
    throw new Error(`failed to signal container ${id} supervisor: ${e.message}`);
  }

  const startedFile = path.join(ctrDir, "started");
  const started = await waitForFile(startedFile, 120_000);
  if (!started) {
    throw new Error(`timed out waiting for unkernel VM to start container ${id}`);
  }
  const statusText = readFileSync(startedFile, "utf8").trim();
  if (statusText.startsWith("error:")) {
    throw new Error(statusText);
  }
}

async function cmdRun(rootDir, rest) {
  const { flags, positionals } = parseSubArgs(rest);
  const id = positionals[0] || `run-${process.pid}`;
  const bundleDir = path.resolve(flags["--bundle"] || flags["-b"] || ".");
  const ctrDir = path.join(rootDir, id);
  mkdirSync(ctrDir, { recursive: true });
  const stateFile = path.join(ctrDir, "state.json");

  const cfgPath = path.join(bundleDir, "config.json");
  const spec = existsSync(cfgPath) ? JSON.parse(readFileSync(cfgPath, "utf8")) : {};
  writeFileSync(
    stateFile,
    JSON.stringify(
      {
        ociVersion: OCI_VERSION,
        id,
        status: "creating",
        pid: process.pid,
        bundle: bundleDir,
        annotations: spec.annotations || {},
      },
      null,
      2,
    ) + "\n",
  );

  // podvm: each relayed signal goes to the payload. One that comes before
  // the payload can get it ends the run as that signal would (128 and its
  // number), never lost.
  let forwardSignal = null;
  const onSig = (sig) => {
    if (forwardSignal) return forwardSignal(sig);
    try {
      const st = readState(rootDir, id);
      if (st) {
        st.status = "stopped";
        writeFileSync(stateFile, JSON.stringify(st, null, 2) + "\n");
      }
    } catch {}
    process.exit(signalCode(sig));
  };
  for (const name of FORWARDED) process.on(`SIG${name}`, () => onSig(name));

  try {
    const code = await executeOciBundle({
      bundleDir,
      stateFile,
      id,
      registerSignalForwarder: (fn) => {
        forwardSignal = fn;
      },
    });
    const st = readState(rootDir, id) || { ociVersion: OCI_VERSION, id, bundle: bundleDir };
    st.status = "stopped";
    writeFileSync(stateFile, JSON.stringify(st, null, 2) + "\n");
    process.exit(code);
  } catch (err) {
    // docker's code of a runtime error: a payload's own exit 1 stays apart.
    process.stderr.write(`unkernel-oci run: ${err.message}\n`);
    process.exit(125);
  }
}

function cmdState(rootDir, rest) {
  const { positionals } = parseSubArgs(rest);
  const id = positionals[0];
  if (!id) throw new Error("state requires container ID");
  const st = readState(rootDir, id);
  if (!st) throw new Error(`container ${id} does not exist`);
  process.stdout.write(JSON.stringify(st, null, 2) + "\n");
}

function cmdKill(rootDir, rest) {
  const { positionals } = parseSubArgs(rest);
  const id = positionals[0];
  const sig = positionals[1] || "SIGTERM";
  if (!id) throw new Error("kill requires container ID");
  const st = readState(rootDir, id);
  if (!st) throw new Error(`container ${id} does not exist`);
  if (!isPidAlive(st.pid)) return;

  const normSig = String(sig).replace(/^SIG/i, "").toUpperCase();
  if (normSig === "KILL" || normSig === "9") {
    try {
      process.kill(st.pid, "SIGKILL");
    } catch {}
    return;
  }
  const ctrDir = path.join(rootDir, id);
  writeFileSync(path.join(ctrDir, "kill-signal"), normSig + "\n");
  try {
    process.kill(st.pid, "SIGUSR2");
  } catch {}
}

function cmdDelete(rootDir, rest) {
  const { flags, positionals } = parseSubArgs(rest);
  const id = positionals[0];
  if (!id) throw new Error("delete requires container ID");
  const force = Boolean(flags["--force"] || flags["-f"]);
  const ctrDir = path.join(rootDir, id);
  if (!existsSync(ctrDir)) {
    if (force) return;
    throw new Error(`container ${id} does not exist`);
  }
  const st = readState(rootDir, id);
  if (st && isPidAlive(st.pid)) {
    if (!force) throw new Error(`cannot delete running container ${id} without --force`);
    try {
      process.kill(st.pid, "SIGKILL");
    } catch {}
  }
  rmSync(ctrDir, { recursive: true, force: true });
}

async function cmdDaemon(rest) {
  const action = rest[0] || "status";
  const sockPath = defaultDaemonSockPath();
  const pidPath = daemonPidPath(sockPath);

  if (action === "status") {
    const pong = await pingDaemon(sockPath, 2000);
    if (pong) {
      process.stdout.write(
        JSON.stringify(
          {
            status: "running",
            pid: pong.pid,
            active: pong.active,
            uptimeMs: pong.uptimeMs,
            kernel: pong.kernel,
            aslr: pong.aslr,
            kwCache: pong.kwCache ?? null,
            cmdline: pong.cmdline ?? null,
            kernelPath: pong.kernelPath ?? null,
            distroPath: pong.distroPath ?? null,
            socket: sockPath,
            pidFile: pidPath,
          },
          null,
          2,
        ) + "\n",
      );
    } else {
      process.stdout.write(
        JSON.stringify(
          {
            status: "stopped",
            socket: sockPath,
            pidFile: pidPath,
          },
          null,
          2,
        ) + "\n",
      );
    }
    return;
  }

  if (action === "stop") {
    const res = await stopDaemon(sockPath, 15_000);
    if (!res.stopped) {
      // If socket was stale, clean up leftover pid/socket if process is dead
      if (existsSync(pidPath)) {
        const pid = Number(readFileSync(pidPath, "utf8").trim());
        if (isPidAlive(pid)) {
          try {
            process.kill(pid, "SIGTERM");
          } catch {}
        }
      }
      process.stdout.write(`unkernel-oci daemon: ${res.reason || "not running"}\n`);
      return;
    }
    // Wait briefly for daemon socket to unlink
    const deadline = Date.now() + 5000;
    while (Date.now() < deadline && existsSync(sockPath)) {
      await new Promise((r) => setTimeout(r, 50));
    }
    process.stdout.write("unkernel-oci daemon: stopped\n");
    return;
  }

  throw new Error(`unsupported daemon action "${action}" (expected: status, stop)`);
}

/** A node with no JSPI by default: the same command again with the flag,
 * once, with each relayed signal sent on to it. Its exit code is the exit
 * code of this process. */
async function jspiOrRestart() {
  if (typeof WebAssembly.Suspending === "function") return;
  if (process.execArgv.includes("--experimental-wasm-jspi")) {
    process.stderr.write("unkernel-oci: this node has no WebAssembly JSPI, also with --experimental-wasm-jspi; Node 24 or later has it\n");
    process.exit(125);
  }
  const child = spawn(process.execPath, ["--experimental-wasm-jspi", ...process.execArgv, ...process.argv.slice(1)], {
    stdio: "inherit",
  });
  for (const name of FORWARDED) {
    process.on(`SIG${name}`, () => {
      try {
        child.kill(`SIG${name}`);
      } catch {}
    });
  }
  const code = await new Promise((resolve) => {
    child.on("error", (e) => {
      process.stderr.write(`unkernel-oci: ${process.execPath}: ${e.message}\n`);
      resolve(125);
    });
    child.on("exit", (status, signal) => resolve(status ?? (signal ? signalCode(signal.replace(/^SIG/, "")) : 125)));
  });
  process.exit(code);
}

async function main() {
  await jspiOrRestart();
  const { global, sub, rest } = parseGlobalAndSubcommand(process.argv.slice(2));
  const rootDir = global.root ? path.resolve(global.root) : defaultRootDir();
  mkdirSync(rootDir, { recursive: true });

  if (sub === "version") {
    process.stdout.write(`unkernel-oci version ${VERSION}\nspec: ${OCI_VERSION}\nengine: unkernel (Linux 7.3 WASM + kwemu aarch64 JIT)\n`);
    return;
  }
  if (sub === "features") {
    process.stdout.write(
      JSON.stringify(
        {
          ociVersionMin: "1.0.0",
          ociVersionMax: OCI_VERSION,
          hooks: [],
          mountOptions: ["ro", "rw", "bind", "rbind"],
          linux: { namespaces: ["mount", "pid", "uts", "ipc", "network"] },
          annotations: {
            "org.unkernel.runtime": "unkernel-oci",
            "org.unkernel.arch": "aarch64",
          },
        },
        null,
        2,
      ) + "\n",
    );
    return;
  }
  if (sub === "help") {
    process.stdout.write(
      `unkernel-oci ${VERSION}: an OCI runtime for linux/arm64 payloads in unkernel (Linux in WebAssembly)\n` +
        `Commands: create, start, run, state, kill, delete, daemon <status|stop>, features, --version\n`,
    );
    return;
  }
  if (sub === "daemon") return await cmdDaemon(rest);
  if (sub === "create") return await cmdCreate(rootDir, rest);
  if (sub === "start") return await cmdStart(rootDir, rest);
  if (sub === "run") return await cmdRun(rootDir, rest);
  if (sub === "state") return cmdState(rootDir, rest);
  if (sub === "kill") return cmdKill(rootDir, rest);
  if (sub === "delete") return cmdDelete(rootDir, rest);

  throw new Error(`unsupported OCI subcommand "${sub}"`);
}

main().catch((err) => {
  process.stderr.write(`unkernel-oci: ${err.message}\n`);
  process.exit(125);
});
