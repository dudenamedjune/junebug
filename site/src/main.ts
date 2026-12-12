import "./landing.css";

const moduleNames = ["counter", "words", "hello"];
const hostNames = ["ts", "c", "py", "swift", "kt"];
const stepAddress = 128;

const moduleUrls: Record<string, string> = {
  counter: "/wasm/counter.wasm",
  words: "/wasm/words.wasm",
  hello: "/wasm/hello.wasm",
};

const sourceText: Record<string, string> = {
  counter: [
    "Counter screen.",
    "Start with count at 0.",
    "Show the count as the title.",
    'Show a "+" button. When clicked, add 1 to count.',
    'Show a "-" button. When clicked, subtract 1 from count.',
  ].join("\n"),
  words: [
    'Remember the source as "the cat and the hat and the bat".',
    "Say the count of the counts, followed by \" distinct words\".",
    'Say the repeated joined with ", ".',
  ].join("\n"),
  hello: 'Say "hello, world".',
};

const sourceFile: Record<string, string> = {
  counter: "counter.jb",
  words: "words.jb",
  hello: "hello.jb",
};

const nextTheme: Record<string, string> = { light: "dark", dark: "light" };
const themeLabel: Record<string, string> = {
  light: "Use dark theme",
  dark: "Use light theme",
};
const themePressed: Record<string, string> = { light: "false", dark: "true" };

type PrintHost = {
  print(text: string): void;
  panic(text: string): void;
};

type ReadyRun = {
  ok: true;
  status: number;
  stdout: string;
  instance: WebAssembly.Instance;
  printed: HTMLElement;
};

type FailedRun = { ok: false; message: string };
type RunResult = ReadyRun | FailedRun;

function showText(node: Element | null, text: string): void {
  if (!node) {
    return;
  }
  node.replaceChildren(document.createTextNode(text));
}

function readExportMemory(instance: WebAssembly.Instance, ptr: number, len: number): string {
  const memory = instance.exports.memory;
  if (!(memory instanceof WebAssembly.Memory)) {
    return "";
  }
  const bytes = new Uint8Array(memory.buffer).subarray(ptr, ptr + len);
  return new TextDecoder().decode(bytes);
}

function startModule(bytes: BufferSource, host: PrintHost): WebAssembly.Instance {
  const compiled = new WebAssembly.Module(bytes);
  const instance = new WebAssembly.Instance(compiled, {
    jb: {
      jb_print(ptr: number, len: number) {
        host.print(readExportMemory(instance, ptr, len));
      },
      jb_panic(ptr: number, len: number) {
        host.panic(readExportMemory(instance, ptr, len));
      },
      jb_paint() {
        return undefined;
      },
      jb_random() {
        return 0;
      },
    },
  });
  return instance;
}

function executeBytes(bytes: ArrayBuffer): RunResult {
  const printed = document.createElement("div");
  try {
    const instance = startModule(bytes, {
      print(text) {
        printed.append(document.createTextNode(text));
      },
      panic(text) {
        printed.append(document.createTextNode(text));
      },
    });
    const entry = instance.exports.jb_entry;
    if (typeof entry !== "function") {
      return { ok: false, message: "The module did not start." };
    }
    const status = Number(entry());
    return { ok: true, status, stdout: printed.textContent ?? "", instance, printed };
  } catch (error) {
    const message = error instanceof Error ? error.message : "The module did not start.";
    return { ok: false, message };
  }
}

async function runNamedModule(name: string): Promise<RunResult> {
  const url = moduleUrls[name];
  if (!url) {
    return { ok: false, message: "The module did not start." };
  }
  const response = await fetch(url);
  if (!response.ok) {
    return { ok: false, message: "The module did not start." };
  }
  return executeBytes(await response.arrayBuffer());
}

function activeModule(): string {
  const pressed = document.querySelector("[data-module-tab][aria-pressed='true']");
  return pressed?.getAttribute("data-module-tab") ?? "counter";
}

function selectModule(name: string): void {
  moduleNames.forEach((candidate) => {
    const tab = document.querySelector(`[data-module-tab="${candidate}"]`);
    tab?.setAttribute("aria-pressed", candidate === name ? "true" : "false");
  });
  showText(document.querySelector("[data-source]"), sourceText[name] ?? "");
  showText(document.querySelector("[data-file]"), sourceFile[name] ?? "");
}

function selectHost(host: string): void {
  hostNames.forEach((name) => {
    const tab = document.getElementById(`t-${name}`);
    const panel = document.getElementById(`p-${name}`);
    const selected = name === host;
    tab?.setAttribute("aria-selected", selected ? "true" : "false");
    tab?.setAttribute("tabindex", selected ? "0" : "-1");
    panel?.toggleAttribute("hidden", !selected);
  });
}

function toggleTheme(): void {
  const root = document.documentElement;
  const current = root.getAttribute("data-jb-theme") ?? "light";
  const upcoming = nextTheme[current] ?? "light";
  root.setAttribute("data-jb-theme", upcoming);
  const button = document.querySelector("[data-theme-toggle]");
  if (!button) {
    return;
  }
  button.setAttribute("aria-pressed", themePressed[upcoming] ?? "false");
  button.setAttribute("aria-label", themeLabel[upcoming] ?? "Use dark theme");
}

function entryStatus(status: number): string {
  if (status === 0) {
    return "jb_entry returned 0";
  }
  return "The module did not start.";
}

function deliverStep(instance: WebAssembly.Instance, step: string, printed: HTMLElement): void {
  const memory = instance.exports.memory;
  const eventFn = instance.exports.jb_event;
  if (!(memory instanceof WebAssembly.Memory) || typeof eventFn !== "function") {
    return;
  }
  new DataView(memory.buffer).setInt32(stepAddress, Number(step), true);
  eventFn(stepAddress, 4);
  showText(document.querySelector("[data-wasm-output]"), printed.textContent ?? "");
}

function rebindSteps(instance: WebAssembly.Instance, printed: HTMLElement): void {
  document.querySelectorAll("[data-count-step]").forEach((button) => {
    const step = button.getAttribute("data-count-step") ?? "0";
    const fresh = button.cloneNode(true);
    if (!(fresh instanceof HTMLElement)) {
      return;
    }
    fresh.addEventListener("click", () => {
      deliverStep(instance, step, printed);
    });
    button.replaceWith(fresh);
  });
}

async function runActive(): Promise<void> {
  const output = document.querySelector("[data-wasm-output]");
  const status = document.querySelector("[data-wasm-status]");
  showText(status, "Running.");
  const result = await runNamedModule(activeModule());
  if (!result.ok) {
    showText(output, "");
    showText(status, result.message);
    return;
  }
  showText(output, result.stdout);
  showText(status, entryStatus(result.status));
  rebindSteps(result.instance, result.printed);
}

function controlName(target: Element, selector: string, attribute: string): string | null {
  const control = target.closest(selector);
  if (!control) {
    return null;
  }
  return control.getAttribute(attribute);
}

function onDocumentClick(event: Event): void {
  const target = event.target;
  if (!(target instanceof Element)) {
    return;
  }
  const moduleName = controlName(target, "[data-module-tab]", "data-module-tab");
  const hostName = controlName(target, "[data-host]", "data-host");
  const themeButton = target.closest("[data-theme-toggle]");
  const runButton = target.closest("[data-run]");
  if (themeButton) {
    toggleTheme();
    return;
  }
  if (moduleName) {
    selectModule(moduleName);
    return;
  }
  if (hostName) {
    selectHost(hostName);
    return;
  }
  if (!runButton) {
    return;
  }
  void runActive();
}

document.addEventListener("click", onDocumentClick);
