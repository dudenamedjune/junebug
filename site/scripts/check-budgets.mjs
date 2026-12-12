#!/usr/bin/env node
import { existsSync, readFileSync } from "node:fs";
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
    return { modules: [], ok: false, detail: "missing metrics" };
  }
  try {
    const parsed = JSON.parse(text);
    if (!Array.isArray(parsed.modules)) {
      return { modules: [], ok: false, detail: "metrics.modules is not a list" };
    }
    return { modules: parsed.modules, ok: true, detail: "ok" };
  } catch (error) {
    const message = error instanceof Error ? error.message : "invalid metrics json";
    return { modules: [], ok: false, detail: message };
  }
}

function moduleReport(module, publicWasmDir, distWasmDir) {
  const publicBytes = readBytes(join(publicWasmDir, module.file ?? ""));
  const distBytes = readBytes(join(distWasmDir, module.file ?? ""));
  const publicSize = publicBytes ? publicBytes.length : null;
  const distSize = distBytes ? distBytes.length : null;
  const abiMajor = module.abi?.major;
  const abiMinor = module.abi?.minor;
  const checks = [
    { name: "abi", pass: abiMajor === 1 && abiMinor === 0 },
    { name: "public", pass: publicSize === module.bytes },
    { name: "dist", pass: distSize === module.bytes },
  ];
  const failed = checks.filter((check) => !check.pass).map((check) => check.name);
  return {
    file: module.file,
    bytes: module.bytes,
    publicBytes: publicSize,
    distBytes: distSize,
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
  const modules = metrics.modules.map((module) => moduleReport(module, paths.publicWasmDir, paths.distWasmDir));
  const jsGzipTotal = chunks.reduce((sum, chunk) => sum + chunk.gzipBytes, 0);
  const chunksOk = chunks.every((chunk) => chunk.ok);
  const modulesOk = modules.every((module) => module.ok);
  const withinBudget = withinJsBudget(jsGzipTotal);
  const indexHtml = html === null ? "missing" : "ok";
  const ok = indexHtml === "ok" && metrics.ok && chunksOk && modulesOk && withinBudget;
  return {
    ok,
    jsGzipLimit: JS_GZIP_LIMIT,
    jsGzipTotal,
    withinBudget,
    indexHtml,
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
    String(module.publicBytes),
    String(module.distBytes),
    `${module.abiMajor}.${module.abiMinor}`,
    module.ok ? "pass" : "fail",
  ]);
  const lines = [
    "# Site budgets",
    "",
    `Initial JS gzip: ${report.jsGzipTotal} / ${report.jsGzipLimit} ${budgetLabel}`,
    "",
    markdownTable(["Asset", "Raw bytes", "Gzip bytes", "Gzip limit", "Status"], jsRows),
    "",
    markdownTable(["Module", "Declared bytes", "public/wasm", "dist/wasm", "ABI", "Status"], wasmRows),
    "",
    "---",
    JSON.stringify(report),
    "",
  ];
  return lines.join("\n");
}

export function defaultPaths(root) {
  return {
    distDir: join(root, "dist"),
    metricsPath: join(root, "src", "generated", "wasm-metrics.json"),
    publicWasmDir: join(root, "public", "wasm"),
    distWasmDir: join(root, "dist", "wasm"),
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
