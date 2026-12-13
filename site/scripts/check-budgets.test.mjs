import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { gzipSync } from "node:zlib";
import { fileURLToPath } from "node:url";
import {
  JS_GZIP_LIMIT,
  defaultPaths,
  evaluateBudgets,
  renderReport,
  withinJsBudget,
} from "./check-budgets.mjs";

const scriptPath = fileURLToPath(new URL("./check-budgets.mjs", import.meta.url));
const wasmBytes = Buffer.from([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]);
const wasmGzip = gzipSync(wasmBytes).length;

function metrics(demos, abi = { major: 2, minor: 0 }) {
  return JSON.stringify({ abi, demos });
}

function passingModules() {
  return [
    {
      id: "01-hello",
      source: "examples/01-hello/main.jb",
      wasmPath: "src/wasm/01-hello.wasm",
      rawBytes: wasmBytes.length,
      gzipBytes: wasmGzip,
    },
  ];
}

function passingFiles() {
  return {
    "dist/index.html": '<!doctype html><script type="module" src="/assets/index.js"></script>',
    "dist/assets/index.js": "console.log('junebug');\nconst url = './01-hello-abc123.wasm';\n",
    "dist/assets/01-hello-abc123.wasm": wasmBytes,
    "src/wasm/01-hello.wasm": wasmBytes,
    "src/generated/wasm-metrics.json": metrics(passingModules()),
  };
}

function writeTree(files) {
  const root = mkdtempSync(join(tmpdir(), "jb-budget-"));
  Object.entries(files).forEach(([relativePath, contents]) => {
    const path = join(root, relativePath);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, contents);
  });
  return root;
}

function withTree(files, check) {
  const root = writeTree(files);
  try {
    return check(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

function withoutFile(files, key) {
  return Object.fromEntries(Object.entries(files).filter(([name]) => name !== key));
}

function reportFor(files) {
  return withTree(files, (root) => evaluateBudgets(defaultPaths(root)));
}

function lastJson(text) {
  const line = text.trim().split("\n").at(-1);
  return JSON.parse(line);
}

test("the gzip ceiling is 160 KB and includes the exact byte", () => {
  assert.equal(JS_GZIP_LIMIT, 163840);
  assert.equal(withinJsBudget(163840), true);
  assert.equal(withinJsBudget(163841), false);
});

test("a matching build passes and prints a markdown table plus json", () => {
  const report = reportFor(passingFiles());
  assert.equal(report.ok, true);
  assert.equal(report.modules[0].abiMajor, 2);
  assert.equal(report.modules[0].abiMinor, 0);
  const text = renderReport(report);
  assert.match(text, /\| Asset \| Raw bytes \| Gzip bytes \| Gzip limit \| Status \|/);
  assert.match(text, /\| Module \| Declared bytes \| source wasm \| hashed wasm \| Gzip \| ABI \| Status \|/);
  assert.match(text, /2\.0 \| pass/);
  const parsed = lastJson(text);
  assert.equal(parsed.ok, true);
  assert.equal(parsed.jsGzipTotal, report.jsGzipTotal);
});

test("the cli exits 0 for a fixture under the budget", () => {
  withTree(passingFiles(), (root) => {
    const result = spawnSync(process.execPath, [scriptPath], {
      env: { ...process.env, SITE_ROOT: root },
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /Initial JS gzip:/);
    assert.equal(lastJson(result.stdout).ok, true);
  });
});

test("gzipped initial JS over 160 KB fails", () => {
  const files = {
    ...passingFiles(),
    "dist/assets/index.js": randomBytes(200_000),
  };
  const report = reportFor(files);
  assert.equal(report.withinBudget, false);
  assert.equal(report.ok, false);
  assert.ok(report.jsGzipTotal > JS_GZIP_LIMIT);
});

test("the cli exits 1 when the gzip budget fails", () => {
  const files = {
    ...passingFiles(),
    "dist/assets/index.js": randomBytes(200_000),
  };
  withTree(files, (root) => {
    const result = spawnSync(process.execPath, [scriptPath], {
      env: { ...process.env, SITE_ROOT: root },
      encoding: "utf8",
    });
    assert.equal(result.status, 1);
    assert.equal(lastJson(result.stdout).ok, false);
  });
});

test("a missing dist index fails closed", () => {
  const files = withoutFile(passingFiles(), "dist/index.html");
  const report = reportFor(files);
  assert.equal(report.indexHtml, "missing");
  assert.equal(report.ok, false);
});

test("a missing source wasm file fails", () => {
  const files = withoutFile(passingFiles(), "src/wasm/01-hello.wasm");
  const report = reportFor(files);
  assert.equal(report.modules[0].sourceBytes, null);
  assert.equal(report.modules[0].ok, false);
  assert.equal(report.ok, false);
});

test("a missing hashed wasm file fails", () => {
  const files = withoutFile(passingFiles(), "dist/assets/01-hello-abc123.wasm");
  const report = reportFor(files);
  assert.equal(report.modules[0].hashedBytes, null);
  assert.equal(report.ok, false);
});

test("a declared byte size that does not match the file fails", () => {
  const modules = passingModules().map((demo) => ({ ...demo, rawBytes: demo.rawBytes + 4 }));
  const files = { ...passingFiles(), "src/generated/wasm-metrics.json": metrics(modules) };
  const report = reportFor(files);
  assert.deepEqual(report.modules[0].failed, ["source", "hashed"]);
  assert.equal(report.ok, false);
});

test("abi major other than 2 fails", () => {
  const files = { ...passingFiles(), "src/generated/wasm-metrics.json": metrics(passingModules(), { major: 1, minor: 0 }) };
  const report = reportFor(files);
  assert.deepEqual(report.modules[0].failed, ["abi"]);
  assert.equal(report.ok, false);
});

test("a docs marker in the landing entry fails", () => {
  const files = {
    ...passingFiles(),
    "dist/assets/index.js": "console.log('iOS hardware is not a verified target');\nconst url = './01-hello-abc123.wasm';\n",
  };
  const report = reportFor(files);
  assert.equal(report.docsLeak, true);
  assert.equal(report.ok, false);
});

test("abi minor other than 0 fails", () => {
  const files = { ...passingFiles(), "src/generated/wasm-metrics.json": metrics(passingModules(), { major: 2, minor: 1 }) };
  const report = reportFor(files);
  assert.deepEqual(report.modules[0].failed, ["abi"]);
  assert.equal(report.ok, false);
});
