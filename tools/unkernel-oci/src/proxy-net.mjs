// SPDX-License-Identifier: MIT
// From unkernel-cross v0.2.0 (MIT, THIRD_PARTY.md), changed for podvm's
// `--podvm-tier=unkernel`.
// Network backend selection for unkernel:
// - Uses HTTP CONNECT tunneling when HTTPS_PROXY / HTTP_PROXY is set (essential
//   in sandboxed/corporate containers with no direct DNS or default route).
// - Falls back cleanly to unkernel's directBackend() when no proxy is configured.
// - Never prints or logs proxy credentials.
import dns from "node:dns";
import net from "node:net";
import tls from "node:tls";
import { NetStack, directBackend } from "unkernel/node";

const CONNECT_TIMEOUT_MS = 30_000;
const FAKE_FIRST = (198 << 24) | (18 << 16); // RFC 2544 benchmark range 198.18.0.0/15

function dotted(n) {
  return `${(n >>> 24) & 255}.${(n >>> 16) & 255}.${(n >>> 8) & 255}.${n & 255}`;
}

function isIpv4(host) {
  return /^\d{1,3}(\.\d{1,3}){3}$/.test(host);
}

function isLoopback(host) {
  return host === "127.0.0.1" || host === "localhost" || host === "::1";
}

export function parseNoProxy(raw) {
  if (!raw) return [];
  return raw
    .split(",")
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
}

export function matchesNoProxy(host, patterns) {
  const h = host.toLowerCase();
  if (isLoopback(h)) return true;
  for (const p of patterns) {
    if (p === "*") return true;
    if (p.startsWith(".")) {
      if (h === p.slice(1) || h.endsWith(p)) return true;
    } else if (h === p || h.endsWith("." + p)) {
      return true;
    }
  }
  return false;
}

/** Parse a proxy URL without exposing credentials in errors or return metadata. */
export function parseProxy(raw) {
  let u;
  try {
    u = new URL(raw);
  } catch {
    throw new Error("invalid proxy URL");
  }
  if (u.protocol !== "http:" && u.protocol !== "https:") {
    throw new Error(`unsupported proxy protocol ${u.protocol} (expected http: or https:)`);
  }
  const host = u.hostname.replace(/^\[|\]$/g, "");
  const port = Number(u.port || (u.protocol === "https:" ? 443 : 80));
  if (!host || !Number.isInteger(port) || port <= 0 || port > 65535) {
    throw new Error("invalid proxy host or port");
  }
  const hasAuth = Boolean(u.username || u.password);
  const auth = hasAuth
    ? "Basic " +
      Buffer.from(
        `${decodeURIComponent(u.username)}:${decodeURIComponent(u.password)}`,
      ).toString("base64")
    : null;
  return {
    host,
    port,
    tls: u.protocol === "https:",
    hasAuth,
    display: `${u.protocol}//${host}:${port}`,
    // Stored as non-enumerable so JSON.stringify/console.log cannot leak credentials
    getAuthHeader: () => auth,
  };
}

export function detectProxyUrl(env = process.env) {
  return (
    env.HTTPS_PROXY ||
    env.https_proxy ||
    env.HTTP_PROXY ||
    env.http_proxy ||
    null
  );
}

/**
 * Create a NetBackend that tunnels TCP connections through an HTTP CONNECT proxy.
 * Guest DNS queries receive deterministic synthetic IPs in 198.18.0.0/15, which are
 * mapped back to the original hostname when opening the CONNECT tunnel so the
 * upstream proxy performs DNS resolution.
 */
export function proxyBackend(options = {}) {
  const raw = options.proxy ?? detectProxyUrl();
  if (!raw) {
    throw new Error("proxyBackend: no proxy URL configured");
  }
  const proxy = parseProxy(raw);
  const noProxy = [
    ...parseNoProxy(options.noProxy ?? process.env.NO_PROXY ?? process.env.no_proxy),
    ...(options.direct ?? []),
  ];
  const connectTimeoutMs = options.connectTimeoutMs ?? CONNECT_TIMEOUT_MS;
  const sockets = new Set();
  const ipToName = new Map();
  const nameToIp = new Map();
  let nextIp = FAKE_FIRST + 1;

  function allocFakeIp(name) {
    let ip = nameToIp.get(name);
    if (ip) return ip;
    if ((nextIp & 0xffff) >= 0xfffe) {
      nextIp = FAKE_FIRST + 1 + ((nextIp - FAKE_FIRST) & 0x1fffe);
    }
    ip = dotted(++nextIp);
    nameToIp.set(name, ip);
    ipToName.set(ip, name);
    return ip;
  }

  function trackSocket(socket, ev) {
    let closed = false;
    const finish = (err) => {
      if (closed) return;
      closed = true;
      sockets.delete(socket);
      ev.onClose(err ?? null);
    };
    socket.on("close", () => finish(socket.errored ?? null));
    socket.on("error", () => {});
    return { finish, isClosed: () => closed };
  }

  function directConnect(host, port, ev) {
    const s = net.connect({ host, port, allowHalfOpen: true, noDelay: true });
    sockets.add(s);
    const state = trackSocket(s, ev);
    const timer = setTimeout(
      () => s.destroy(new Error("connect timeout")),
      connectTimeoutMs,
    );
    s.on("connect", () => {
      clearTimeout(timer);
      ev.onConnect();
    });
    s.on("data", (b) => {
      if (!state.isClosed()) {
        ev.onData(new Uint8Array(b.buffer, b.byteOffset, b.byteLength));
      }
    });
    s.on("end", () => {
      if (!state.isClosed()) ev.onEnd();
    });
    s.on("drain", () => {
      if (!state.isClosed()) ev.onDrain();
    });
    return {
      write: (u8) => {
        if (!s.destroyed) s.write(u8);
      },
      end: () => {
        if (!s.destroyed) s.end();
      },
      destroy: () => {
        clearTimeout(timer);
        state.finish(null);
        s.destroy();
      },
      pause: () => s.pause(),
      resume: () => s.resume(),
      get buffered() {
        return s.writableLength;
      },
    };
  }

  function connect({ host: addr, port }, ev) {
    const host = ipToName.get(addr) ?? addr;
    if (matchesNoProxy(host, noProxy)) {
      return directConnect(host, port, ev);
    }

    const socket = proxy.tls
      ? tls.connect({ host: proxy.host, port: proxy.port, servername: proxy.host })
      : net.connect({ host: proxy.host, port: proxy.port, allowHalfOpen: true, noDelay: true });
    sockets.add(socket);
    const state = trackSocket(socket, ev);
    let connected = false;
    let headerBuf = "";
    const pendingWrites = [];
    let pendingEnd = false;
    const timer = setTimeout(
      () => socket.destroy(new Error(`proxy CONNECT ${host}:${port} timeout`)),
      connectTimeoutMs,
    );

    const fail = (message) => {
      clearTimeout(timer);
      state.finish(new Error(message));
      socket.destroy();
    };

    const writeNow = (u8) => {
      try {
        if (!socket.destroyed) socket.write(u8);
      } catch (e) {
        fail(e.message);
      }
    };

    socket.on(proxy.tls ? "secureConnect" : "connect", () => {
      const authority = `${host}:${port}`;
      const authHeader = proxy.getAuthHeader();
      socket.write(
        `CONNECT ${authority} HTTP/1.1\r\n` +
          `Host: ${authority}\r\n` +
          (authHeader ? `Proxy-Authorization: ${authHeader}\r\n` : "") +
          `Proxy-Connection: keep-alive\r\n\r\n`,
      );
    });

    socket.on("data", (chunk) => {
      if (connected) {
        if (!state.isClosed()) {
          ev.onData(new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength));
        }
        return;
      }
      headerBuf += chunk.toString("latin1");
      const sep = headerBuf.indexOf("\r\n\r\n");
      if (sep < 0) {
        if (headerBuf.length > 64 * 1024) {
          fail("proxy CONNECT response header exceeded 64 KiB");
        }
        return;
      }
      const head = headerBuf.slice(0, sep);
      const rest = Buffer.from(headerBuf.slice(sep + 4), "latin1");
      const statusLine = head.split("\r\n")[0] ?? "";
      const status = Number((/^HTTP\/1\.[01] (\d{3})/.exec(statusLine) ?? [])[1] ?? 0);
      if (status !== 200) {
        fail(`proxy CONNECT ${host}:${port} refused: ${statusLine || "empty response"}`);
        return;
      }
      connected = true;
      clearTimeout(timer);
      ev.onConnect();
      for (const u8 of pendingWrites.splice(0)) writeNow(u8);
      if (pendingEnd && !socket.destroyed) socket.end();
      if (rest.length && !state.isClosed()) {
        ev.onData(new Uint8Array(rest.buffer, rest.byteOffset, rest.byteLength));
      }
    });

    socket.on("end", () => {
      if (connected && !state.isClosed()) ev.onEnd();
    });
    socket.on("drain", () => {
      if (connected && !state.isClosed()) ev.onDrain();
    });

    return {
      write: (u8) => {
        if (connected) writeNow(u8);
        else if (pendingWrites.length < 512) pendingWrites.push(u8);
      },
      end: () => {
        if (connected) {
          if (!socket.destroyed) socket.end();
        } else {
          pendingEnd = true;
        }
      },
      destroy: () => {
        clearTimeout(timer);
        state.finish(null);
        socket.destroy();
      },
      pause: () => socket.pause(),
      resume: () => socket.resume(),
      get buffered() {
        return socket.writableLength;
      },
    };
  }

  return {
    proxyDisplay: proxy.display,
    connect,
    lookup(name) {
      if (isIpv4(name)) return Promise.resolve([name]);
      if (matchesNoProxy(name, noProxy)) {
        return dns.promises
          .lookup(name, { family: 4, all: true })
          .then((addrs) => addrs.map((a) => a.address));
      }
      return Promise.resolve([allocFakeIp(name)]);
    },
    close() {
      for (const s of sockets) s.destroy();
      sockets.clear();
    },
  };
}

/**
 * Create a NetStack appropriate for this host: HTTP CONNECT proxy if configured,
 * otherwise directBackend().
 */
export function createNetStack(options = {}) {
  if (options.offline) return undefined;
  const proxyUrl = options.proxy ?? detectProxyUrl();
  const backend = proxyUrl ? proxyBackend({ proxy: proxyUrl, noProxy: options.noProxy }) : directBackend();
  return new NetStack({
    backend,
    hostLoopback: options.hostLoopback ?? true,
    log: options.log,
  });
}
