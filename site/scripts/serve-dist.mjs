import { createServer } from "node:http";
import { existsSync, readFileSync, statSync } from "node:fs";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { replyFor } from "../src/docs/replay.mjs";

const site = fileURLToPath(new URL("..", import.meta.url));
const dist = join(site, "dist");
const headerFile = readFileSync(join(site, "public", "_headers"), "utf8");
const policyLine = headerFile.split("\n").find((line) => line.includes("Content-Security-Policy:"));
if (policyLine === undefined) {
  throw new Error("missing Content-Security-Policy in public/_headers");
}
const policy = policyLine.slice(policyLine.indexOf(":") + 1).trim();

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".ico": "image/x-icon",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".json": "application/json",
  ".map": "application/json",
};

const fileFor = (urlPath) => {
  const decoded = decodeURIComponent((urlPath ?? "/").split("?")[0] ?? "/");
  if (decoded === "/docs" || decoded === "/docs/") {
    return join(dist, "index.html");
  }
  const relative = decoded === "/" ? "index.html" : decoded.replace(/^\/+/, "");
  const full = normalize(join(dist, relative));
  const inside = full === dist || full.startsWith(`${dist}${sep}`);
  if (!inside || !existsSync(full)) {
    return null;
  }
  if (!statSync(full).isFile()) {
    return null;
  }
  return full;
};

const port = Number(process.env.PORT ?? 4173);
const host = "127.0.0.1";

createServer((request, response) => {
  const headers = {
    "Content-Security-Policy": policy,
    "X-Content-Type-Options": "nosniff",
    "Cache-Control": "no-cache",
  };
  const url = new URL(request.url ?? "/", `http://${host}`);
  if (request.method === "GET" && url.pathname === "/api/docs/stream") {
    const reply = replyFor(url.searchParams.get("q") ?? "");
    response.writeHead(reply.status, {
      ...headers,
      "Content-Type": "application/x-ndjson; charset=utf-8",
      "Cache-Control": "no-store",
    });
    response.end(reply.body);
    return;
  }
  const file = fileFor(request.url);
  if (file === null) {
    response.writeHead(404, { ...headers, "Content-Type": "text/plain; charset=utf-8" });
    response.end("missing");
    return;
  }
  const body = readFileSync(file);
  response.writeHead(200, {
    ...headers,
    "Content-Type": types[extname(file)] ?? "application/octet-stream",
    "Content-Length": body.byteLength,
  });
  response.end(body);
}).listen(port, host, () => {
  process.stdout.write(`serving ${dist} at http://${host}:${port}\n`);
});
