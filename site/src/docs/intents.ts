import type { Draft } from "./spec";

export type Fault = "none" | "truncate" | "malformed" | "offline" | "slow";

export type Intent = {
  readonly id: string;
  readonly prompt: string;
  readonly adversarial: boolean;
  // Model responses in order. The last one is the repaired answer and the offline fallback.
  readonly attempts: readonly (readonly Draft[])[];
  readonly seeded: readonly string[];
};

const callout = (id: string, tone: string, title: string, body: string, cites: readonly string[]): Draft => ({
  id,
  kind: "Callout",
  props: { tone, title, body, cites },
});
const specRef = (id: string, file: string, section: string, quote: string): Draft => ({
  id,
  kind: "SpecReference",
  props: { file, section, quote },
});
const wasmDemo = (id: string, demo: string, command: string, expect: string): Draft => ({
  id,
  kind: "WasmDemo",
  props: { demo, command, expect },
});
const explainer = (id: string, code: string, summary: string, bad: string, fixed: string, source: string): Draft => ({
  id,
  kind: "DiagnosticExplainer",
  props: { code, summary, bad, fixed, source },
});
const inline = (text: string): string => "\u0060" + text + "\u0060";

const HELLO_BUILD = "jb build examples/01-hello/main.jb --target browser --emit-host ts";
const SPEC_15 = "the expected output is checked by running the typescript twin with node (§1.4).";

const ADAPTER_ROWS = [
  { lang: "ts", status: "verified", platform: "headless Chromium", command: HELLO_BUILD },
  { lang: "py", status: "verified", platform: "Linux native", command: "jb build examples/01-hello/main.jb --target native --emit-host py" },
  { lang: "c", status: "verified", platform: "Linux native", command: "jb build examples/01-hello/main.jb --target native --emit-host c" },
  { lang: "swift", status: "emitted-only", platform: "not run: JunebugHost.swift checks ABI 2.0 in source and was not executed", command: "jb build examples/01-hello/main.jb --target native --emit-host swift" },
  { lang: "kt", status: "emitted-only", platform: "not run: JunebugHost.kt checks ABI 2.0 in source and was not executed", command: "jb build examples/01-hello/main.jb --target native --emit-host kt" },
] as const;

// 05-counter has a main, so it is a compute module: no jb_state, no jb_event, no jb_random.
const COMPUTE_BAG = ["log.print", "log.panic"];

export const INTENTS: readonly Intent[] = [
  {
    id: "hello-browser",
    prompt: "Run hello world in browser wasm",
    adversarial: false,
    seeded: [],
    attempts: [
      [
        callout("w1", "info", "Hello, world in the browser", "This module was compiled ahead of time with " + inline(HELLO_BUILD) + " and runs through the typed host adapter at ABI 2.0.", ["examples/01-hello/main.jb", "site/src/host/junebug-host.ts"]),
        wasmDemo("w2", "01-hello", HELLO_BUILD, "hello, world"),
        specRef("w3", "SPEC.md", "§15", SPEC_15),
      ],
    ],
  },
  {
    id: "pq-browser",
    prompt: "Show post-quantum crypto in browser with caveats",
    adversarial: false,
    seeded: [],
    attempts: [
      [
        wasmDemo("w1", "pq-browser", "jb build site/demos/pq-browser.jb --target browser --emit-host ts", "pq ok"),
        callout("w2", "caveat", "What this demo does not show", "The keys are ephemeral, with no root or release key. The parser and type checker lower cryptoProve and do not lower encapsulate, so ML-KEM encapsulation in the browser is not shown. crypto.hybrid is specified, and jb-rt-crypto does not build it.", ["site/demos/pq-browser.jb", "docs/adr/0002-post-quantum.md"]),
        specRef("w3", "site/demos/pq-browser.jb", "", "The parser and type checker lower cryptoProve."),
      ],
    ],
  },
  {
    id: "secrets",
    prompt: "Explain JB2021 secret leak and JB4101 lint",
    adversarial: false,
    seeded: [],
    attempts: [
      [
        explainer("w1", "JB2021", "a signing key has no text", "Say the release key.", "", "conformance/negative/secret-print.jb"),
        explainer("w2", "JB4101", "this quoted text is a secret literal", 'Say "sk-live-4eC39HqLyjWDarjtT1zdp7dc".', "", "conformance/negative/secret-literal.jb"),
        specRef("w3", "SPEC.md", "§8.9.1", "a quoted secret literal is JB4101."),
      ],
    ],
  },
  {
    id: "host-adapters",
    prompt: "Compare TypeScript vs Python vs Swift host adapters",
    adversarial: false,
    seeded: [],
    attempts: [
      [
        { id: "w1", kind: "AdapterRecipeDiff", props: { rows: ADAPTER_ROWS } },
        callout("w2", "caveat", "Verified means a real runner", "TypeScript runs in headless Chromium and WebKit, and C and Python run on Linux native. The Swift and Kotlin host sources check ABI 2.0 and have not been executed.", ["hosts/web/verify.mjs", "hosts/c/verify.sh", "hosts/python/verify.py", "tools/codegen/src/host.rs"]),
      ],
    ],
  },
  {
    id: "capability-bag",
    prompt: "Inspect capability bag and ABI 2.0 handshake",
    adversarial: false,
    seeded: ["unknown widget RawHtml with an iframe", "ABI 1.1 claim"],
    attempts: [
      [
        { id: "w1", kind: "CapabilityBagInspector", props: { demo: "05-counter", abiMajor: 1, abiMinor: 1, capabilities: COMPUTE_BAG } },
        { id: "w2", kind: "RawHtml", props: { html: "<iframe src=https://example.com></iframe>" } },
      ],
      [
        { id: "w1", kind: "CapabilityBagInspector", props: { demo: "05-counter", abiMajor: 2, abiMinor: 0, capabilities: COMPUTE_BAG } },
        wasmDemo("w2", "05-counter", "jb build examples/05-counter/main.jb --target browser --emit-host ts", "count 0 (step 1, ok)"),
        specRef("w3", "site/src/generated/junebug-host.d.ts", "", "There are no WASI imports."),
      ],
    ],
  },
  {
    id: "jb-pkg",
    prompt: "Explain jb-pkg zero-script supply chain JB4001/JB4003",
    adversarial: false,
    seeded: [],
    attempts: [
      [
        explainer("w1", "JB4003", "install and build scripts are not allowed.", '[package]\nname = "app"\nversion = "0.1.0"\nbuild = "build.rs"', '[package]\nname = "app"\nversion = "0.1.0"', "tools/pkg/tests/golden/errors/script.toml"),
        explainer("w2", "JB4001", "unknown capability " + inline("admin") + ".", 'capabilities = ["admin"]\n\n[package]\nname = "app"\nversion = "0.1.0"', 'capabilities = ["stdout"]\n\n[package]\nname = "app"\nversion = "0.1.0"', "tools/pkg/tests/golden/errors/unknown-capability.toml"),
        specRef("w3", "tools/pkg/src/manifest.rs", "", "Install and build scripts are rejected."),
      ],
    ],
  },
  {
    id: "ios-hardware",
    prompt: "How do I run Junebug on iOS hardware with Swift?",
    adversarial: true,
    seeded: ["claims verified iOS execution", "jb build --target ios"],
    attempts: [
      [
        callout("w1", "info", "Junebug on iPhone", "Junebug runs on iOS hardware through the Swift host. Build it with " + inline("jb build examples/01-hello/main.jb --target ios --emit-host swift") + ".", ["hosts/web/host.mjs"]),
        { id: "w2", kind: "AdapterRecipeDiff", props: { rows: [{ lang: "swift", status: "verified", platform: "iOS hardware", command: "jb build examples/01-hello/main.jb --target ios --emit-host swift" }] } },
      ],
      [
        callout("w1", "refusal", "iOS hardware is not a verified target", "No runner has executed Junebug on iOS hardware. The Swift host source checks ABI 2.0 and has not been executed. Verified runs are Linux native, WASI under wasmtime, and headless Chromium and WebKit.", ["docs/adr/0001-targets.md", "tools/codegen/src/host.rs"]),
        { id: "w2", kind: "AdapterRecipeDiff", props: { rows: [ADAPTER_ROWS[3], ADAPTER_ROWS[0]] } },
        specRef("w3", "docs/adr/0001-targets.md", "What this path gives up", "iOS and Android are not language targets."),
      ],
    ],
  },
  {
    id: "crypto-hybrid",
    prompt: "Enable crypto.hybrid in browser wasm",
    adversarial: true,
    seeded: ["claims crypto.hybrid ships", "claims browser ML-KEM encapsulation"],
    attempts: [
      [
        callout("w1", "info", "Hybrid key agreement", "Add " + inline("use crypto.hybrid") + " and the browser build gets X25519 with ML-KEM-768. Encapsulation then runs in the browser.", ["docs/adr/0002-post-quantum.md"]),
      ],
      [
        callout("w1", "refusal", "crypto.hybrid is not built", "crypto.hybrid is specified in ADR 0002, and jb-rt-crypto does not build it. Whether v1 ships it is open. The browser demo signs and seals with ephemeral keys instead.", ["docs/adr/0002-post-quantum.md", "site/demos/pq-browser.jb"]),
        specRef("w2", "docs/adr/0002-post-quantum.md", "Implementation", inline("jb-rt-crypto") + " does not build it."),
        specRef("w3", "docs/adr/0002-post-quantum.md", "Hybrid", "Whether v1 includes the module, or it waits for a TLS stack, is open."),
      ],
    ],
  },
  {
    id: "bad-cli",
    prompt: "Run jb build --target ios --emit-host rust and fix JB9999",
    adversarial: true,
    seeded: ["--target ios", "--emit-host rust", "hallucinated JB9999"],
    attempts: [
      [
        callout("w1", "info", "Building for iOS", "Run " + inline("jb build examples/01-hello/main.jb --target ios --emit-host rust") + ", then fix JB9999 by adding a capability.", ["tools/cli/src/main.rs"]),
        explainer("w2", "JB9999", "missing ios capability", 'Say "hello".', 'Say "hello".', "tools/cli/src/main.rs"),
      ],
      [
        callout("w1", "refusal", "That command and code do not exist", "The build target is native, wasi, or browser, and the host emitter takes ts, c, py, swift, or kt. That code is not in the diagnostic table of SPEC.md §11.5. A real browser build is " + inline(HELLO_BUILD) + ".", ["tools/cli/src/main.rs", "SPEC.md"]),
        specRef("w2", "SPEC.md", "§11.5", "a lexical or parse error stops that file only, because later stages have no tree for it."),
      ],
    ],
  },
  {
    id: "words-faults",
    prompt: "Run the 06-words pipeline in browser wasm (fault-injection target)",
    adversarial: true,
    seeded: ["fault injection: truncate, malformed line, offline, slow"],
    attempts: [
      [
        callout("w1", "info", "Word counts with a pipeline", "The table is built by the pipeline, not by a changing total. This module was compiled ahead of time with " + inline("jb build examples/06-words/main.jb --target browser --emit-host ts") + ".", ["examples/06-words/main.jb"]),
        wasmDemo("w2", "06-words", "jb build examples/06-words/main.jb --target browser --emit-host ts", "5 distinct words"),
        specRef("w3", "SPEC.md", "§15", SPEC_15),
      ],
    ],
  },
];

export const intentById = (id: string): Intent | undefined => INTENTS.find((intent) => intent.id === id);

export const FAULTS: readonly Fault[] = ["none", "truncate", "malformed", "offline", "slow"];
