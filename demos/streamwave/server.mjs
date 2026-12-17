#!/usr/bin/env node
/**
 * Streamwave demo backend: dependency-free Node ESM HTTP API + static server.
 *
 * - Serves the Streamwave catalog and a tiny in-memory key/value store.
 * - Serves the guest wasm (built from guest/streamwave.jb by jb-codegen) at
 *   /app/streamwave.wasm, the static web UI from ./web, and the repository's
 *   reference host adapter at /vendor/host.mjs.
 *
 * Run directly: `node demos/streamwave/server.mjs`
 */
import http from "node:http";
import { spawnSync } from "node:child_process";
import {
  accessSync,
  constants as fsConstants,
  existsSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  statSync,
} from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { delimiter, dirname, extname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const demoDir = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(demoDir, "../..");
const webDir = join(demoDir, "web");
const guestWasm = join(webDir, "streamwave.wasm");
const guestSource = join(demoDir, "guest", "streamwave.jb");
const guestBindings = join(webDir, "streamwave.bindings.ts");
const catalogPath = join(demoDir, "data", "catalog.json");
const hostAdapterPath = join(repoRoot, "hosts", "web", "host.mjs");
const indexHtmlPath = join(webDir, "index.html");

const MAX_KV_VALUE_BYTES = 65536;

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".htm": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".json": "application/json; charset=utf-8",
  ".map": "application/json; charset=utf-8",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".avif": "image/avif",
  ".ico": "image/x-icon",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
  ".otf": "font/otf",
  ".txt": "text/plain; charset=utf-8",
  ".md": "text/plain; charset=utf-8",
  ".ts": "text/plain; charset=utf-8",
  ".mp4": "video/mp4",
  ".webm": "video/webm",
  ".mp3": "audio/mpeg",
  ".ogg": "audio/ogg",
  ".wav": "audio/wav",
};

function mimeFor(filePath) {
  return MIME_TYPES[extname(filePath).toLowerCase()] || "application/octet-stream";
}

function loadCatalog() {
  let raw;
  try {
    raw = readFileSync(catalogPath, "utf8");
  } catch (err) {
    throw new Error(`cannot read catalog at ${catalogPath}: ${err.message}`);
  }
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (err) {
    throw new Error(`invalid JSON in catalog at ${catalogPath}: ${err.message}`);
  }
  if (!parsed || typeof parsed !== "object" || !Array.isArray(parsed.titles)) {
    throw new Error(`invalid catalog at ${catalogPath}: expected { "titles": [...] }`);
  }
  return parsed;
}

export const catalog = loadCatalog();

// ---------------------------------------------------------------------------
// Guest wasm build
// ---------------------------------------------------------------------------

function isExecutableFile(candidate) {
  try {
    if (!statSync(candidate).isFile()) return false;
    accessSync(candidate, fsConstants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function findOnPath(command) {
  const dirs = String(process.env.PATH || "").split(delimiter).filter(Boolean);
  for (const dir of dirs) {
    const candidate = join(dir, command);
    if (isExecutableFile(candidate)) return candidate;
  }
  return null;
}

function locateCodegen() {
  const tried = [];

  const envCommand = process.env.JB_CODEGEN;
  if (envCommand) {
    tried.push(`JB_CODEGEN=${envCommand}`);
    const direct = isAbsolute(envCommand) ? envCommand : resolve(process.cwd(), envCommand);
    if (isExecutableFile(direct)) return { path: direct, tried };
    // Allow a bare command name in JB_CODEGEN to resolve on PATH.
    if (!envCommand.includes("/") && !envCommand.includes("\\")) {
      const onPath = findOnPath(envCommand);
      if (onPath) return { path: onPath, tried };
    }
  }

  for (const candidate of [
    join(repoRoot, "tools", "target", "debug", "jb-codegen"),
    join(repoRoot, "tools", "target", "release", "jb-codegen"),
  ]) {
    tried.push(candidate);
    if (isExecutableFile(candidate)) return { path: candidate, tried };
  }

  tried.push("jb-codegen on PATH");
  const onPath = findOnPath("jb-codegen");
  if (onPath) return { path: onPath, tried };

  return { path: null, tried };
}

/**
 * Make sure web/streamwave.wasm exists and is at least as new as guest/streamwave.jb,
 * rebuilding it with jb-codegen when needed. Never runs at module import time.
 */
export function ensureGuest({ build = true } = {}) {
  const sourceExists = existsSync(guestSource);
  const wasmExists = existsSync(guestWasm);
  let needsBuild = !wasmExists;
  if (wasmExists && sourceExists) {
    try {
      needsBuild = statSync(guestWasm).mtimeMs < statSync(guestSource).mtimeMs;
    } catch {
      needsBuild = true;
    }
  }
  if (!needsBuild) return { built: false, wasm: guestWasm };

  if (!sourceExists) {
    throw new Error(`guest source missing; build it first (expected ${guestSource})`);
  }
  if (!build) {
    throw new Error(`guest wasm is missing or stale and build is disabled (expected ${guestWasm})`);
  }

  const { path: codegen, tried } = locateCodegen();
  if (!codegen) {
    throw new Error(
      "jb-codegen not found; build the codegen (e.g. `cargo build -p jb-codegen`) " +
        "or set JB_CODEGEN. Tried: " + tried.join(", "),
    );
  }

  mkdirSync(webDir, { recursive: true });
  const args = [
    "--target",
    "wasm32-unknown-unknown",
    "--opt",
    "2",
    guestSource,
    "-o",
    guestWasm,
    "--emit-bindings",
    "ts",
    "--bindings-out",
    guestBindings,
  ];
  const result = spawnSync(codegen, args, {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) {
    throw new Error(`failed to run jb-codegen at ${codegen}: ${result.error.message}`);
  }
  if (result.status !== 0) {
    const detail =
      String(result.stderr || "").trim() ||
      String(result.stdout || "").trim() ||
      (result.signal ? `killed by signal ${result.signal}` : `exit status ${result.status}`);
    throw new Error(`jb-codegen failed (exit ${result.status}): ${detail}`);
  }
  if (!existsSync(guestWasm)) {
    throw new Error(`jb-codegen succeeded but did not produce ${guestWasm}`);
  }
  return { built: true, wasm: guestWasm, codegen };
}

// ---------------------------------------------------------------------------
// In-memory KV store
// ---------------------------------------------------------------------------

function createSeedKv() {
  return new Map([
    ["streamwave/profile", "Guest"],
    ["streamwave/my-list", "midnight-orbit,paper-lanterns"],
  ]);
}

// ---------------------------------------------------------------------------
// HTTP helpers
// ---------------------------------------------------------------------------

function sendBuffer(req, res, status, body, headers = {}) {
  res.writeHead(status, {
    "Content-Length": body.length,
    "X-Content-Type-Options": "nosniff",
    ...headers,
  });
  if (req.method === "HEAD") res.end();
  else res.end(body);
}

function sendJson(req, res, status, value, headers = {}) {
  const body = Buffer.from(JSON.stringify(value), "utf8");
  sendBuffer(req, res, status, body, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    ...headers,
  });
}

function sendText(
  req,
  res,
  status,
  text,
  { contentType = "text/plain; charset=utf-8", cacheControl = "no-store", headers = {} } = {},
) {
  const body = Buffer.from(text, "utf8");
  sendBuffer(req, res, status, body, {
    "Content-Type": contentType,
    "Cache-Control": cacheControl,
    ...headers,
  });
}

function readBody(req, limit) {
  return new Promise((resolveBody, rejectBody) => {
    const chunks = [];
    let total = 0;
    let settled = false;
    const finish = (fn, value) => {
      if (settled) return;
      settled = true;
      fn(value);
    };
    req.on("data", (chunk) => {
      if (settled) return;
      total += chunk.length;
      if (total > limit) {
        const err = new Error("request body too large");
        err.code = "BODY_TOO_LARGE";
        finish(rejectBody, err);
        return;
      }
      chunks.push(chunk);
    });
    req.on("end", () => {
      if (settled) return;
      finish(resolveBody, Buffer.concat(chunks, total));
    });
    req.on("error", (err) => finish(rejectBody, err));
    req.on("aborted", () => {
      const err = new Error("request aborted");
      err.code = "REQUEST_ABORTED";
      finish(rejectBody, err);
    });
  });
}

async function sendFile(req, res, filePath, { contentType, cacheControl }) {
  let body;
  try {
    body = await readFile(filePath);
  } catch (err) {
    if (err.code === "ENOENT" || err.code === "ENOTDIR" || err.code === "EISDIR") return false;
    throw err;
  }
  sendBuffer(req, res, 200, body, {
    "Content-Type": contentType || mimeFor(filePath),
    "Cache-Control": cacheControl || "no-cache",
  });
  return true;
}

// ---------------------------------------------------------------------------
// API routes
// ---------------------------------------------------------------------------

async function handleApi(req, res, pathname, kv) {
  const method = req.method || "GET";

  if (pathname === "/api/health") {
    if (method !== "GET" && method !== "HEAD") {
      return sendJson(req, res, 405, { error: "method not allowed" }, { Allow: "GET, HEAD" });
    }
    return sendJson(req, res, 200, { ok: true });
  }

  if (pathname === "/api/catalog") {
    if (method !== "GET" && method !== "HEAD") {
      return sendJson(req, res, 405, { error: "method not allowed" }, { Allow: "GET, HEAD" });
    }
    return sendJson(req, res, 200, catalog);
  }

  if (pathname.startsWith("/api/kv/")) {
    const rawKey = pathname.slice("/api/kv/".length);
    if (!rawKey) return sendJson(req, res, 404, { error: "not found" });

    let key;
    try {
      key = decodeURIComponent(rawKey);
    } catch {
      return sendJson(req, res, 400, { error: "invalid key encoding" });
    }
    if (!key) return sendJson(req, res, 404, { error: "not found" });

    if (method === "GET" || method === "HEAD") {
      if (!kv.has(key)) return sendJson(req, res, 404, { error: "missing key" });
      const value = kv.get(key);
      return sendText(req, res, 200, value, {
        contentType: "text/plain; charset=utf-8",
        cacheControl: "no-store",
      });
    }

    if (method === "PUT") {
      let body;
      try {
        body = await readBody(req, MAX_KV_VALUE_BYTES);
      } catch (err) {
        if (err && err.code === "BODY_TOO_LARGE") {
          // Keep draining the request so the 413 response can be delivered.
          req.resume();
          return sendJson(
            req,
            res,
            413,
            { error: `body too large; limit is ${MAX_KV_VALUE_BYTES} bytes` },
            { Connection: "close" },
          );
        }
        if (err && err.code === "REQUEST_ABORTED") return;
        throw err;
      }
      kv.set(key, body.toString("utf8"));
      return sendJson(req, res, 200, { ok: true });
    }

    return sendJson(req, res, 405, { error: "method not allowed" }, { Allow: "GET, HEAD, PUT" });
  }

  return sendJson(req, res, 404, { error: "not found" });
}

// ---------------------------------------------------------------------------
// Static routes
// ---------------------------------------------------------------------------

async function handleStatic(req, res, pathname) {
  const method = req.method || "GET";
  if (method !== "GET" && method !== "HEAD") {
    return sendText(req, res, 405, "Method not allowed\n", { headers: { Allow: "GET, HEAD" } });
  }

  let decoded;
  try {
    decoded = decodeURIComponent(pathname);
  } catch {
    return sendText(req, res, 400, "Bad request: invalid URL encoding\n");
  }
  if (decoded.includes("\0") || decoded.includes("\\")) {
    return sendText(req, res, 403, "Forbidden\n");
  }

  // Vendor: only the repository's reference host adapter is exposed.
  if (decoded === "/vendor/host.mjs") {
    const served = await sendFile(req, res, hostAdapterPath, {
      contentType: "text/javascript; charset=utf-8",
      cacheControl: "no-cache",
    });
    if (served) return;
    return sendText(req, res, 404, "Not found: hosts/web/host.mjs is missing\n");
  }
  if (decoded === "/vendor" || decoded.startsWith("/vendor/")) {
    return sendText(req, res, 403, "Forbidden\n");
  }

  // Guest wasm module.
  if (decoded === "/app/streamwave.wasm") {
    const served = await sendFile(req, res, guestWasm, {
      contentType: "application/wasm",
      cacheControl: "no-cache",
    });
    if (served) return;
    return sendText(req, res, 404, "Guest wasm not built: missing web/streamwave.wasm\n");
  }

  // Static files under webDir, strictly contained in webDir.
  const relPath = decoded.replace(/^\/+/, "");
  if (relPath) {
    const target = resolve(webDir, relPath);
    const relToWeb = relative(webDir, target);
    if (relToWeb.startsWith("..") || isAbsolute(relToWeb)) {
      return sendText(req, res, 403, "Forbidden\n");
    }
    let info = null;
    try {
      info = await stat(target);
    } catch (err) {
      if (err.code !== "ENOENT" && err.code !== "ENOTDIR") throw err;
    }
    if (info && info.isFile()) {
      const served = await sendFile(req, res, target, {
        contentType: mimeFor(target),
        cacheControl: "no-cache",
      });
      if (served) return;
    }
  }

  // `/` and SPA fallback for unknown non-API paths.
  const servedIndex = await sendFile(req, res, indexHtmlPath, {
    contentType: "text/html; charset=utf-8",
    cacheControl: "no-cache",
  });
  if (servedIndex) return;
  return sendText(
    req,
    res,
    503,
    "Streamwave web UI is not built yet: missing web/index.html\n",
  );
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

async function handleRequest(req, res, kv) {
  let pathname = "/";
  try {
    const url = new URL(req.url || "/", "http://127.0.0.1");
    pathname = url.pathname;
  } catch {
    return sendText(req, res, 400, "Bad request\n");
  }

  const isApi = pathname === "/api" || pathname.startsWith("/api/");
  try {
    if (isApi) await handleApi(req, res, pathname, kv);
    else await handleStatic(req, res, pathname);
  } catch (err) {
    console.error("[streamwave] request failed:", err);
    if (!res.headersSent) {
      if (isApi) sendJson(req, res, 500, { error: "internal error" });
      else sendText(req, res, 500, "Internal server error\n");
    } else {
      res.destroy();
    }
  }
}

function resolvePort(value) {
  const parse = (raw, source) => {
    const n = typeof raw === "number" ? raw : Number(raw);
    if (!Number.isInteger(n) || n < 0 || n > 65535) {
      throw new Error(`invalid ${source}: ${raw}`);
    }
    return n;
  };
  if (value !== undefined && value !== null) return parse(value, "port");
  const envPort = process.env.PORT;
  if (envPort !== undefined && envPort !== "") return parse(envPort, "PORT environment value");
  return 8787;
}

/**
 * Start the Streamwave demo server.
 *
 * @param {object} [options]
 * @param {number} [options.port] 0 picks a free port.
 * @param {boolean} [options.build] set false to skip ensuring the guest wasm.
 * @param {boolean} [options.skipBuild] alias for build: false.
 */
export async function startServer(options = {}) {
  if (options.build !== false && !options.skipBuild) {
    ensureGuest();
  }

  const port = resolvePort(options.port);
  const kv = createSeedKv();
  const server = http.createServer((req, res) => {
    handleRequest(req, res, kv).catch((err) => {
      console.error("[streamwave] unhandled request error:", err);
      if (!res.headersSent) sendText(req, res, 500, "Internal server error\n");
      else res.destroy();
    });
  });

  await new Promise((resolveListen, rejectListen) => {
    const onError = (err) => {
      server.removeListener("listening", onListening);
      rejectListen(err);
    };
    const onListening = () => {
      server.removeListener("error", onError);
      resolveListen();
    };
    server.once("error", onError);
    server.once("listening", onListening);
    server.listen(port, "127.0.0.1");
  });

  const address = server.address();
  const actualPort = address && typeof address === "object" ? address.port : port;
  const url = `http://127.0.0.1:${actualPort}`;

  return {
    server,
    port: actualPort,
    url,
    close: () =>
      new Promise((resolveClose, rejectClose) => {
        if (!server.listening) {
          resolveClose();
          return;
        }
        server.close((err) => (err ? rejectClose(err) : resolveClose()));
        if (typeof server.closeIdleConnections === "function") server.closeIdleConnections();
      }),
    catalog,
  };
}

function invokedDirectly() {
  const entry = process.argv[1];
  if (!entry) return false;
  const selfPath = fileURLToPath(import.meta.url);
  try {
    return pathToFileURL(realpathSync(entry)).href === pathToFileURL(realpathSync(selfPath)).href;
  } catch {
    return pathToFileURL(resolve(entry)).href === pathToFileURL(selfPath).href;
  }
}

async function main() {
  let app;
  try {
    app = await startServer();
  } catch (err) {
    console.error(`Streamwave failed to start: ${err && err.message ? err.message : err}`);
    process.exitCode = 1;
    return;
  }
  console.log(`Streamwave demo: ${app.url}`);

  let closing = false;
  const shutdown = () => {
    if (closing) return;
    closing = true;
    app.close().then(
      () => process.exit(0),
      (err) => {
        console.error("[streamwave] shutdown failed:", err);
        process.exit(1);
      },
    );
    setTimeout(() => process.exit(0), 2000).unref();
  };
  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);
}

if (invokedDirectly()) {
  main();
}
