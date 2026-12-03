// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
// Managed unkernel VM session with SMP, JIT, persistent ext4 data disk,
// 9p mounts, host commands, transparent proxy networking, bounded exec,
// and streaming pipe spawn.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  bundledBoot,
  bundledKernelUrl,
  checkSupport,
  createImageFromKwsparse,
  createKernel,
  fetchDistro,
  nodeFs,
} from "unkernel/node";
import {
  customKernelPath,
  defaultCacheDir,
  defaultCpus,
  defaultDataDisk,
  kernelCmdline,
} from "./config.mjs";
import { createNetStack } from "./proxy-net.mjs";

const moduleCache = new Map();
async function loadModuleFromFile(wasmPath) {
  let mod = moduleCache.get(wasmPath);
  if (!mod) {
    mod = await WebAssembly.compile(readFileSync(wasmPath));
    moduleCache.set(wasmPath, mod);
  }
  return mod;
}

export function resolveKernelWasmPath(explicit = null) {
  if (explicit) return path.resolve(explicit);
  return customKernelPath() || fileURLToPath(bundledKernelUrl);
}

export async function ensureDataDisk(dataPath, log = () => {}, kernelPath = null) {
  if (existsSync(dataPath)) return false;
  mkdirSync(path.dirname(dataPath), { recursive: true });
  const mod = await loadModuleFromFile(resolveKernelWasmPath(kernelPath));
  const boot = bundledBoot(mod);
  if (!boot.datadisk) {
    throw new Error("bundled kernel wasm has no unkernel.datadisk template section");
  }
  const res = await createImageFromKwsparse(dataPath, boot.datadisk);
  log(`[disk] created persistent data disk ${dataPath} (${Math.round(res.size / 1048576)} MiB)`);
  return true;
}

export class UnkernelSession {
  constructor(vm, info) {
    this.vm = vm;
    this.info = info;
    this.closed = false;
  }

  static async boot(options = {}) {
    const support = await checkSupport();
    if (!support.ok) {
      throw new Error(`JSPI/WebAssembly runtime unsupported:\n${support.problems.join("\n")}`);
    }

    const distroName = options.distro || "debian";
    const cacheDir = options.cacheDir || defaultCacheDir();
    const memoryMiB = options.memoryMiB ?? 4096;
    const cpus = options.cpus ?? defaultCpus();
    const jit = options.jit ?? true;
    const offline = options.offline ?? false;
    const log = options.log ?? (() => {});
    // Guest ASLR: true keeps the kernel default; false turns it off at boot
    // (config.mjs, ociAslr).
    const aslr = options.aslr ?? true;
    // The cache sizes of kwemu: null keeps the kernel's default
    // (config.mjs, ociKwCache).
    const kwCache = options.kwCache ?? null;

    const t0 = performance.now();
    const distroPath =
      options.distroPath ??
      (await fetchDistro(distroName, {
        cacheDir,
        onProgress(p) {
          if (p.stage === "download" && p.total && p.loaded === 0) {
            log(`[distro] downloading ${p.file} (${(p.total / 1048576).toFixed(1)} MiB)...`);
          } else if (p.stage === "done" && !p.cached) {
            log(`[distro] verified ${p.file}`);
          }
        },
      }));

    const kernelPath = resolveKernelWasmPath(options.kernelPath || null);
    const isCustomKernel = kernelPath !== fileURLToPath(bundledKernelUrl);

    const disks = [];
    let dataDiskPath = null;
    if (options.dataDisk !== false) {
      dataDiskPath =
        typeof options.dataDisk === "string"
          ? options.dataDisk
          : defaultDataDisk(distroName);
      await ensureDataDisk(dataDiskPath, log, kernelPath);
      disks.push({
        kind: "file",
        path: dataDiskPath,
        snapshot: Boolean(options.ephemeralDisk),
      });
    }

    const mounts = {};
    for (const [guestPath, spec] of Object.entries(options.mounts || {})) {
      if (typeof spec === "string") {
        mounts[guestPath] = { fs: nodeFs(spec), readOnly: false };
      } else if (spec && typeof spec === "object" && "host" in spec) {
        mounts[guestPath] = { fs: nodeFs(spec.host), readOnly: Boolean(spec.readOnly) };
      } else {
        mounts[guestPath] = spec;
      }
    }

    const net = createNetStack({
      offline,
      proxy: options.proxy,
      hostLoopback: true,
      log: options.verbose ? log : () => {},
    });

    const kernelBytes = new Uint8Array(readFileSync(kernelPath));
    // undefined (no kw.cache) leaves the bundled command line to unkernel.
    const cmdline = kernelCmdline(kernelBytes, kwCache);
    const vm = await createKernel({
      kernel: kernelBytes,
      cmdline,
      distro: distroPath,
      memoryMiB,
      cpus,
      jit,
      net,
      disks,
      mounts,
      commands: options.commands,
      onOutput: options.onConsoleOutput,
      log: options.verbose ? log : () => {},
    });

    // Wait for kwtty readiness rather than sleeping a fixed duration.
    const readyTimeout = options.bootTimeoutMs ?? 120_000;
    const probe = await vm.exec("true", [], { user: "root", timeout: readyTimeout });
    if (probe.exitCode !== 0) {
      await vm.stop({ code: 1, reason: "readiness probe failed" }).catch(() => {});
      throw new Error(`guest readiness probe failed with exit ${probe.exitCode}`);
    }

    // Guest ASLR off: the same effect as `norandmaps` for each process that
    // starts after this write (each payload). The value read back is what
    // the session reports; a guest that refuses the write keeps ASLR on, and
    // the session says so instead of a guess.
    let guestAslr = null;
    if (!aslr) {
      const r = await vm.exec(
        "/bin/sh",
        ["-c", "echo 0 > /proc/sys/kernel/randomize_va_space; cat /proc/sys/kernel/randomize_va_space"],
        { user: "root", timeout: readyTimeout },
      );
      guestAslr = Number.parseInt(String(r.stdout ?? "").trim(), 10);
      if (guestAslr !== 0) {
        log(
          `[aslr] the guest kept randomize_va_space ${Number.isNaN(guestAslr) ? "unknown" : guestAslr} ` +
            `(exit ${r.exitCode}); guest ASLR stays on`,
        );
      }
    }

    const bootMs = performance.now() - t0;
    return new UnkernelSession(vm, {
      distro: distroName,
      distroPath,
      kernelPath,
      isCustomKernel,
      dataDiskPath,
      memoryMiB,
      cpus,
      jit,
      aslr: guestAslr === null ? true : guestAslr !== 0,
      kwCache,
      cmdline: cmdline ?? null,
      bootMs,
    });
  }

  /** Run a command on pipes with a hard runtime timeout (unlike raw vm.exec). */
  async exec(file, args = [], opts = {}) {
    const { timeoutMs = 300_000, connectTimeoutMs = 60_000, ...rest } = opts;
    const ac = new AbortController();
    const timer =
      timeoutMs > 0
        ? setTimeout(() => ac.abort(new Error(`command timed out after ${timeoutMs} ms`)), timeoutMs)
        : null;
    try {
      return await this.vm.exec(file, args, {
        user: "root",
        timeout: connectTimeoutMs,
        signal: ac.signal,
        ...rest,
      });
    } finally {
      if (timer) clearTimeout(timer);
    }
  }

  /** Run a shell script on pipes with a hard timeout. */
  async sh(script, opts = {}) {
    return this.exec("/bin/sh", ["-c", script], opts);
  }

  /**
   * Spawn a command on pipes (`pty: false`) and stream stdout/stderr live.
   * Both streams are always drained so the shared vsock connection never stalls.
   */
  async stream(file, args = [], opts = {}) {
    const {
      onStdout = (chunk) => process.stdout.write(chunk),
      onStderr = (chunk) => process.stderr.write(chunk),
      timeoutMs = 0,
      input = null,
      user = "root",
      cwd,
      env,
      connectTimeoutMs = 60_000,
    } = opts;

    const proc = await this.vm.spawn(file, args, {
      pty: false,
      user,
      cwd,
      env,
      timeout: connectTimeoutMs,
    });

    let timedOut = false;
    let timer = null;
    if (timeoutMs > 0) {
      timer = setTimeout(() => {
        timedOut = true;
        try {
          proc.kill("TERM");
        } catch {}
        setTimeout(() => {
          try {
            proc.kill("KILL");
          } catch {}
        }, 3000).unref();
      }, timeoutMs);
    }

    const outChunks = [];
    const errChunks = [];
    const drainOut = proc.stdout.pipeTo(
      new WritableStream({
        write(chunk) {
          if (opts.capture) outChunks.push(chunk);
          if (onStdout) onStdout(chunk);
        },
      }),
    );
    const drainErr = proc.stderr.pipeTo(
      new WritableStream({
        write(chunk) {
          if (opts.capture) errChunks.push(chunk);
          if (onStderr) onStderr(chunk);
        },
      }),
    );

    if (input != null) {
      const writer = proc.stdin.getWriter();
      const bytes = typeof input === "string" ? new TextEncoder().encode(input) : input;
      await writer.write(bytes);
      await writer.close();
    } else {
      await proc.stdin.close().catch(() => {});
    }

    const end = await proc.ended;
    await Promise.allSettled([drainOut, drainErr]);
    if (timer) clearTimeout(timer);

    const exitCode =
      end.type === "exit"
        ? end.code
        : end.type === "signal"
          ? 128 + end.signal
          : 1;
    const signal = end.type === "signal" ? end.signal : null;
    const decode = (chunks) => Buffer.concat(chunks.map((c) => Buffer.from(c))).toString("utf8");

    return {
      exitCode,
      signal,
      timedOut,
      end,
      stdout: opts.capture ? decode(outChunks) : "",
      stderr: opts.capture ? decode(errChunks) : "",
    };
  }

  async mount(guestPath, hostDir, opts = {}) {
    return this.vm.mount(guestPath, nodeFs(hostDir), opts);
  }

  async addCommand(name, handler, opts) {
    return this.vm.addCommand(name, handler, opts);
  }

  async close({ timeoutMs = 30_000 } = {}) {
    if (this.closed) return { code: 0, kind: "already-closed" };
    this.closed = true;
    try {
      // Flush ext4 data disk cleanly before powering off.
      await this.exec("sync", [], { timeoutMs: 10_000 }).catch(() => {});
      this.vm.write("poweroff\n");
      const exited = await Promise.race([
        this.vm.exited,
        new Promise((resolve) =>
          setTimeout(() => resolve({ code: -1, kind: "timeout" }), timeoutMs),
        ),
      ]);
      if (exited.kind === "timeout") {
        await this.vm.stop({ code: 0, reason: "poweroff timeout" }).catch(() => {});
      }
      return exited;
    } catch {
      await this.vm.stop({ code: 0, reason: "close fallback" }).catch(() => {});
      return { code: 0, kind: "stopped" };
    }
  }
}
