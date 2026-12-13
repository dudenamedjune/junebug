import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const quoted = (value) => JSON.stringify(value);

const callout = (id, tone, title, body, cites) =>
  `${id} = Callout(${quoted(tone)}, ${quoted(title)}, ${quoted(body)}, [${cites.map(quoted).join(", ")}])`;

const specRef = (id, file, section, quote) =>
  `${id} = SpecReference(${quoted(file)}, ${quoted(section)}, ${quoted(quote)})`;

const wasmDemo = (id, demo, command, expect) =>
  `${id} = WasmDemo(${quoted(demo)}, ${quoted(command)}, ${quoted(expect)})`;

const bag = (id, demo, major, minor, capabilities) =>
  `${id} = CapabilityBagInspector(${quoted(demo)}, ${major}, ${minor}, [${capabilities.map(quoted).join(", ")}])`;

const explainer = (id, code, summary, bad, fixed, source) =>
  `${id} = DiagnosticExplainer(${quoted(code)}, ${quoted(summary)}, ${quoted(bad)}, ${quoted(fixed)}, ${quoted(source)})`;

const row = (lang, status, platform, command) =>
  `{lang: ${quoted(lang)}, status: ${quoted(status)}, platform: ${quoted(platform)}, command: ${quoted(command)}}`;

const HELLO_BUILD = "jb build examples/01-hello/main.jb --target browser --emit-host ts";

export const PHASE_ONE = [
  "root = Doc([w1, w2, w3, w4, w5, w6])",
  callout("w1", "info", "Phase one", "All six widgets.", ["SPEC.md"]),
  specRef("w2", "SPEC.md", "§1", "A short quote."),
  wasmDemo("w3", "01-hello", HELLO_BUILD, "hello, world"),
  bag("w4", "01-hello", 2, 0, ["log.print", "log.panic", "random", "store.snapshot"]),
  explainer("w5", "JB2021", "a signing key has no text", "Say the release key.", "", "conformance/negative/secret-print.jb"),
  `w6 = AdapterRecipeDiff([${row("ts", "verified", "headless Chromium", HELLO_BUILD)}])`,
];

const eventLine = (event) => JSON.stringify(event);

export const linesFor = (statements, widgets) => [
  eventLine({ type: "attempt", attempt: 1, because: null }),
  ...statements.map((text) => eventLine({ type: "statement", text })),
  eventLine({ type: "done", attempts: 1, widgets }),
];

export const RETRY_LINES = [
  eventLine({ type: "attempt", attempt: 1, because: null }),
  eventLine({ type: "statement", text: "root = Doc([w1])" }),
  eventLine({ type: "statement", text: callout("w1", "info", "Attempt one", "First try.", []) }),
  eventLine({ type: "attempt", attempt: 2, because: "unknown-cli" }),
  eventLine({ type: "statement", text: "root = Doc([w1])" }),
  eventLine({ type: "statement", text: callout("w1", "info", "Attempt two", "Second try.", []) }),
  eventLine({ type: "done", attempts: 2, widgets: 1 }),
];

const KILL_LINES = [
  eventLine({ type: "attempt", attempt: 1, because: null }),
  eventLine({ type: "fallback", reason: "kill-switch" }),
];

const manifest = JSON.parse(
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), "generated", "fallback-manifest.json"), "utf8"),
);

const refusalLines = () => {
  const entry = manifest.entries.find((item) => item.id === "crypto-hybrid");
  if (entry === undefined) {
    return linesFor([], 0);
  }
  return linesFor(entry.statements, 3);
};

const bodyOf = (lines) => `${lines.join("\n")}\n`;

export const replyFor = (query) => {
  if (query === "rate-limited") {
    return { status: 429, body: "" };
  }
  if (query === "server-error") {
    return { status: 500, body: "" };
  }
  if (query === "retry-restart") {
    return { status: 200, body: bodyOf(RETRY_LINES) };
  }
  if (query === "kill-switch" || query === "Run hello world in browser wasm") {
    return { status: 200, body: bodyOf(KILL_LINES) };
  }
  if (query === "refusal") {
    return { status: 200, body: bodyOf(refusalLines()) };
  }
  return { status: 200, body: bodyOf(linesFor(PHASE_ONE, 6)) };
};
