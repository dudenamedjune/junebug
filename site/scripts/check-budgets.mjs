#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

export const JS_GZIP_LIMIT = 163840;

function readText(path) {
  if (!existsSync(path)) {
    return null;
  }
  return readFileSync(path, "utf8");
}

function readBytes(path) {
  if (!existsSync(path)) {
    return null;
  }
  return readFileSync(path);
}

function unique(items) {
  return items.filter((item, index) => items.indexOf(item) === index);
}

export function scriptSources(html) {
  const pattern = /<script\b[^>]*\bsrc=["']([^"']+\.js)["'][^>]*>/gi;
  const sources = [...html.matchAll(pattern)].map((match) => match[1]);
  return unique(sources).filter((src) => isLocalScript(src));
}

function isLocalScript(src) {
  if (src.startsWith("http://") || src.startsWith("https://") || src.startsWith("//")) {
    return false;
  }
  return true;
}

function distFile(distDir, src) {
  const relative = src.replace(/^\//, "").split("?")[0];
  return join(distDir, relative);
}

function chunkReport(distDir, src) {
  const bytes = readBytes(distFile(distDir, src));
  if (!bytes) {
    return { file: src, rawBytes: 0, gzipBytes: 0, ok: false, detail: "missing" };
  }
  return {
    file: src,
    rawBytes: bytes.length,
    gzipBytes: gzipSync(bytes).length,
    ok: true,
    detail: "ok",
  };
}

function readMetrics(path) {
  const text = readText(path);
  if (text === null) {
    return { demos: [], abi: null, ok: false, detail: "missing metrics" };
  }
  try {
    const parsed = JSON.parse(text);
    if (!Array.isArray(parsed.demos)) {
      return { demos: [], abi: parsed.abi ?? null, ok: false, detail: "metrics.demos is not a list" };
    }
    return { demos: parsed.demos, abi: parsed.abi ?? null, ok: true, detail: "ok" };
  } catch (error) {
    const message = error instanceof Error ? error.message : "invalid metrics json";
    return { demos: [], abi: null, ok: false, detail: message };
  }
}

function listDir(path) {
  if (!existsSync(path)) {
    return [];
  }
  return readdirSync(path);
}

function hashedWasm(distDir, id) {
  const assetsDir = join(distDir, "assets");
  const names = listDir(assetsDir).filter((name) => name.startsWith(`${id}-`) && name.endsWith(".wasm"));
  if (names.length !== 1) {
    return { bytes: null, referenced: false };
  }
  const file = names[0];
  const referenced = listDir(assetsDir)
    .filter((name) => name.endsWith(".js"))
    .some((name) => {
      const text = readText(join(assetsDir, name));
      return text !== null && text.includes(file);
    });
  return { bytes: readBytes(join(assetsDir, file)), referenced };
}

function moduleReport(demo, root, distDir, abi) {
  const sourceBytes = readBytes(join(root, String(demo.wasmPath ?? "")));
  const hashed = hashedWasm(distDir, String(demo.id ?? ""));
  const sourceSize = sourceBytes ? sourceBytes.length : null;
  const hashedSize = hashed.bytes ? hashed.bytes.length : null;
  const gzipSize = sourceBytes ? gzipSync(sourceBytes).length : null;
  const abiMajor = abi?.major;
  const abiMinor = abi?.minor;
  const checks = [
    { name: "abi", pass: abiMajor === 2 && abiMinor === 0 },
    { name: "source", pass: sourceSize === demo.rawBytes },
    { name: "hashed", pass: hashedSize === demo.rawBytes && hashed.referenced },
    { name: "gzip", pass: gzipSize === demo.gzipBytes },
  ];
  const failed = checks.filter((check) => !check.pass).map((check) => check.name);
  return {
    file: String(demo.id ?? ""),
    bytes: demo.rawBytes,
    gzipBytes: demo.gzipBytes,
    sourceBytes: sourceSize,
    hashedBytes: hashedSize,
    measuredGzip: gzipSize,
    abiMajor,
    abiMinor,
    ok: failed.length === 0,
    failed,
  };
}

export function withinJsBudget(gzipBytes) {
  return gzipBytes <= JS_GZIP_LIMIT;
}

export function evaluateBudgets(paths) {
  const indexPath = join(paths.distDir, "index.html");
  const html = readText(indexPath);
  const chunks = html === null ? [] : scriptSources(html).map((src) => chunkReport(paths.distDir, src));
  const metrics = readMetrics(paths.metricsPath);
  const modules = metrics.demos.map((demo) => moduleReport(demo, paths.root, paths.distDir, metrics.abi));
  const jsGzipTotal = chunks.reduce((sum, chunk) => sum + chunk.gzipBytes, 0);
  const chunksOk = chunks.every((chunk) => chunk.ok);
  const modulesOk = modules.every((module) => module.ok);
  const withinBudget = withinJsBudget(jsGzipTotal);
  const indexHtml = html === null ? "missing" : "ok";
  const docsLeak = chunks.some((chunk) => {
    const text = readText(distFile(paths.distDir, chunk.file));
    return text !== null && text.includes("iOS hardware is not a verified target");
  });
  const ok = indexHtml === "ok" && metrics.ok && chunksOk && modulesOk && withinBudget && !docsLeak;
  return {
    ok,
    jsGzipLimit: JS_GZIP_LIMIT,
    jsGzipTotal,
    withinBudget,
    indexHtml,
    docsLeak,
    metrics: metrics.detail,
    chunks,
    modules,
  };
}

function markdownTable(headers, rows) {
  const head = `| ${headers.join(" | ")} |`;
  const rule = `| ${headers.map(() => "---").join(" | ")} |`;
  const body = rows.map((row) => `| ${row.join(" | ")} |`).join("\n");
  return [head, rule, body].filter((line) => line.length > 0).join("\n");
}

export function renderReport(report) {
  const budgetLabel = report.withinBudget ? "pass" : "fail";
  const jsRows = report.chunks.map((chunk) => [
    chunk.file,
    String(chunk.rawBytes),
    String(chunk.gzipBytes),
    String(report.jsGzipLimit),
    chunk.ok && report.withinBudget ? "pass" : "fail",
  ]);
  const wasmRows = report.modules.map((module) => [
    String(module.file),
    String(module.bytes),
    String(module.sourceBytes),
    String(module.hashedBytes),
    String(module.measuredGzip),
    `${module.abiMajor}.${module.abiMinor}`,
    module.ok ? "pass" : "fail",
  ]);
  const lines = [
    "# Site budgets",
    "",
    `Initial JS gzip: ${report.jsGzipTotal} / ${report.jsGzipLimit} ${budgetLabel}`,
    `Docs marker on landing entry: ${report.docsLeak ? "fail" : "pass"}`,
    "",
    markdownTable(["Asset", "Raw bytes", "Gzip bytes", "Gzip limit", "Status"], jsRows),
    "",
    markdownTable(["Module", "Declared bytes", "source wasm", "hashed wasm", "Gzip", "ABI", "Status"], wasmRows),
    "",
    "---",
    JSON.stringify(report),
    "",
  ];
  return lines.join("\n");
}

export function defaultPaths(root) {
  return {
    root,
    distDir: join(root, "dist"),
    metricsPath: join(root, "src", "generated", "wasm-metrics.json"),
  };
}

function siteRoot() {
  if (process.env.SITE_ROOT) {
    return process.env.SITE_ROOT;
  }
  return join(dirname(fileURLToPath(import.meta.url)), "..");
}

function isDirectRun() {
  const entry = process.argv[1];
  if (!entry) {
    return false;
  }
  return fileURLToPath(import.meta.url) === resolve(entry);
}

if (isDirectRun()) {
  const report = evaluateBudgets(defaultPaths(siteRoot()));
  process.stdout.write(renderReport(report));
  if (!report.ok) {
    process.exit(1);
  }
}
