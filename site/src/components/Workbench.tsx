import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { DEMO_MODULES, DEMO_ORDER, demoModule, type DemoModuleId } from "../data/modules";
import { PQ_BROWSER_CAVEAT } from "../data/pq-caveat";
import metrics from "../generated/wasm-metrics.json";
import { openRecording, runModule } from "../host/junebug-host";
import { useLive } from "../live";
import { prefersReducedMotion } from "../motion";
import { DEMO_WASM_URL } from "../wasm/urls";
import { Icon, WindowDots } from "./Icon";
import { moveTab, useTabMotion } from "./tabs";

type Phase = "idle" | "loading" | "error" | "success";

type DemoProblem = {
  readonly title: string;
  readonly detail: string;
  readonly hint: string;
};

type TabPhase =
  | { readonly kind: "idle" }
  | { readonly kind: "loading"; readonly attempt: number }
  | { readonly kind: "success"; readonly attempt: number; readonly stdout: string }
  | { readonly kind: "error"; readonly attempt: number; readonly problem: DemoProblem };

type Loaded =
  | { readonly kind: "idle" }
  | { readonly kind: "success"; readonly attempt: number; readonly stdout: string }
  | { readonly kind: "error"; readonly attempt: number; readonly problem: DemoProblem };

const START_TITLE = "The module did not start.";
const EXIT_TITLE = "The module exited with a failure.";
const HINT = "This site runs host ABI 1.0. Reload to fetch the current build.";

const blankTabs = (): Readonly<Record<DemoModuleId, TabPhase>> => ({
  "01-hello": { kind: "idle" },
  "06-words": { kind: "idle" },
  "05-counter": { kind: "idle" },
  "pq-browser": { kind: "idle" },
});

const blankAttempts = (): Readonly<Record<DemoModuleId, number>> => ({
  "01-hello": 0,
  "06-words": 0,
  "05-counter": 0,
  "pq-browser": 0,
});

const isAbort = (error: unknown): boolean => error instanceof DOMException && error.name === "AbortError";

const sourceClass = (prose: boolean, active: boolean): string => {
  const tone = prose ? "code prose" : "code";
  const shown = active ? " on" : "";
  return `${tone}${shown}`;
};

const problemFrom = (error: unknown): DemoProblem => ({
  title: START_TITLE,
  detail: error instanceof Error ? error.message : START_TITLE,
  hint: HINT,
});

const exitProblem = (status: number, stderr: string): DemoProblem => ({
  title: EXIT_TITLE,
  detail: stderr.length > 0 ? stderr : `jb_entry returned ${status}`,
  hint: HINT,
});

const readModule = (): DemoModuleId => {
  if (typeof window === "undefined") {
    return "01-hello";
  }
  const value = new URLSearchParams(window.location.search).get("module");
  const found = DEMO_ORDER.find((id) => id === value);
  return found ?? "01-hello";
};

const metricFor = (id: DemoModuleId) => {
  const found = metrics.demos.find((demo) => demo.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
};

const loadOne = async (id: DemoModuleId, attempt: number, signal: AbortSignal): Promise<Loaded> => {
  try {
    const response = await fetch(DEMO_WASM_URL[id], { signal });
    if (!response.ok) {
      return {
        kind: "error",
        attempt,
        problem: { title: START_TITLE, detail: `missing ${id}.wasm (${response.status})`, hint: HINT },
      };
    }
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (signal.aborted) {
      return { kind: "idle" };
    }
    const recording = openRecording();
    const outcome = await runModule(bytes, recording);
    const transcript = recording.transcript();
    if (outcome.status !== 0) {
      return { kind: "error", attempt, problem: exitProblem(outcome.status, transcript.stderr) };
    }
    return { kind: "success", attempt, stdout: transcript.stdout };
  } catch (error) {
    if (signal.aborted || isAbort(error)) {
      return { kind: "idle" };
    }
    return { kind: "error", attempt, problem: problemFrom(error) };
  }
};

const pulseRail = (comet: HTMLElement | null): void => {
  if (comet === null || prefersReducedMotion()) {
    return;
  }
  const vertical = window.matchMedia("(min-width: 960px)").matches;
  const axis = vertical ? "translateY" : "translateX";
  comet.animate(
    [
      { transform: `${axis}(-100%)`, opacity: 0 },
      { opacity: 1, offset: 0.25 },
      { opacity: 1, offset: 0.8 },
      { transform: `${axis}(100%)`, opacity: 0 },
    ],
    { duration: 560, easing: "cubic-bezier(0.4, 0, 0.2, 1)", fill: "none" },
  );
};

const Stdout = ({ text }: { readonly text: string }) => (
  <pre className="stdout" data-wasm-output>
    {text}
  </pre>
);

const Foot = ({
  phase,
  rawBytes,
  gzipBytes,
}: {
  readonly phase: Phase;
  readonly rawBytes: number;
  readonly gzipBytes: number;
}) => {
  if (phase === "loading" || phase === "idle") {
    return (
      <div className="out-foot">
        <span>Checking ABI 1.0</span>
      </div>
    );
  }
  if (phase === "success") {
    return (
      <div className="out-foot">
        <span className="ok-dot" data-wasm-status>
          jb_entry returned 0
        </span>
        <span>Ran in this tab</span>
        <span data-raw-bytes={rawBytes} data-gzip-bytes={gzipBytes}>
          {rawBytes} raw bytes, {gzipBytes} gzip bytes
        </span>
      </div>
    );
  }
  return (
    <div className="out-foot">
      <span data-wasm-status>The module did not run</span>
    </div>
  );
};

export const Workbench = () => {
  const say = useLive();
  const listRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLElement>(null);
  const benchRef = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);
  const [moduleId, setModuleId] = useState<DemoModuleId>("01-hello");
  const [tabs, setTabs] = useState(blankTabs);
  const [attempts, setAttempts] = useState(blankAttempts);
  const motion = useTabMotion(listRef, moduleId, "data-module-tab");
  const current = demoModule(moduleId);
  const size = metricFor(moduleId);
  const tab = tabs[moduleId];
  const phase: Phase = tab.kind;
  const problem = tab.kind === "error" ? tab.problem : null;
  const stdout = tab.kind === "success" ? tab.stdout : "";

  useEffect(() => {
    setModuleId(readModule());
  }, []);

  useEffect(() => {
    const node = benchRef.current;
    if (node === null) {
      return undefined;
    }
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        setSeen(true);
      }
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const waitingForScreen = !seen && attempts[moduleId] === 0;
    if (waitingForScreen) {
      return undefined;
    }
    const attempt = attempts[moduleId];
    const controller = new AbortController();
    setTabs((map) => ({ ...map, [moduleId]: { kind: "loading", attempt } }));
    loadOne(moduleId, attempt, controller.signal).then((next) => {
      if (controller.signal.aborted || next.kind === "idle") {
        return;
      }
      setTabs((map) => {
        const currentTab = map[moduleId];
        const newer = currentTab.kind !== "idle" && currentTab.attempt > next.attempt;
        if (newer) {
          return map;
        }
        return { ...map, [moduleId]: next };
      });
      if (next.kind === "success") {
        pulseRail(railRef.current);
        say(`${moduleId}.wasm ran. jb_entry returned 0.`);
        return;
      }
      if (next.kind === "error") {
        say(next.problem.title);
      }
    });
    return () => controller.abort();
  }, [seen, moduleId, attempts, say]);

  const rerun = (id: DemoModuleId) => {
    setAttempts((map) => ({ ...map, [id]: map[id] + 1 }));
  };

  const onPick = (id: DemoModuleId) => {
    setModuleId(id);
    rerun(id);
  };

  const onTabsKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = moveTab(DEMO_ORDER, moduleId, event.key);
    if (next === null) {
      return;
    }
    event.preventDefault();
    onPick(next);
    listRef.current?.querySelector<HTMLButtonElement>(`[data-module-tab="${next}"]`)?.focus();
  };

  return (
    <section className="sec" aria-labelledby="wb-h">
      <div className="wrap">
        <div className="sec-head reveal">
          <span className="kicker">Playground</span>
          <h2 className="h-sec" id="wb-h">
            Run real Junebug in this tab
          </h2>
          <p>
            Each module was compiled from .jb to .wasm when this site was built. The active module loads when this workbench is on screen.
          </p>
        </div>
        <div
          className="win wb reveal"
          id="workbench"
          data-workbench
          data-state={phase}
          data-module={moduleId}
          data-jb-theme="dark"
          ref={benchRef}
          role="region"
          aria-label="Junebug wasm workbench"
        >
          <div className="win-bar wb-bar">
            <WindowDots />
            <span className="file">
              <span data-file>{current.file}</span>
              <span className="arrow" aria-hidden="true">
                →
              </span>
              <span className="file-badge">wasm</span>
            </span>
            <div className="tabs" role="group" aria-label="Module" ref={listRef} onKeyDown={onTabsKey}>
              {DEMO_MODULES.map((module) => (
                <button
                  className="tab"
                  type="button"
                  data-module-tab={module.id}
                  aria-pressed={module.id === moduleId}
                  key={module.id}
                  onClick={() => onPick(module.id)}
                >
                  {module.id}
                </button>
              ))}
              <span className="tab-ind" aria-hidden="true" style={motion} />
            </div>
            <div className="wb-actions">
              <button className="btn btn-text" type="button" data-reset onClick={() => rerun(moduleId)}>
                <Icon name="reset" small />
                Reset
              </button>
              <button className="btn btn-tonal" type="button" data-run onClick={() => rerun(moduleId)}>
                <Icon name="play" small />
                Run
              </button>
            </div>
          </div>
          <div className="wb-grid">
            <div className="wb-src">
              <div className="pane-h">
                Source <span className="ro">read only</span>
              </div>
              <div className="stack">
                {DEMO_MODULES.map((module) => {
                  const active = module.id === moduleId;
                  return (
                    <pre
                      key={module.id}
                      className={sourceClass(module.prose, active)}
                      data-mod={module.id}
                      aria-label={module.label}
                      inert={active ? undefined : true}
                    >
                      <code>
                        {module.lines.map((line, index) => (
                          <span className="ln" key={`${module.id}-${index}`}>
                            {line.map((piece, pieceIndex) => (
                              <span className={piece.mark === "plain" ? undefined : piece.mark} key={pieceIndex}>
                                {piece.text}
                              </span>
                            ))}
                          </span>
                        ))}
                      </code>
                    </pre>
                  );
                })}
              </div>
              <div className="legend" aria-label="Highlight classes">
                <span className="hl-stem">stem</span>
                <span className="hl-literal">value literal</span>
                <span className="hl-name">value name</span>
                <span className="hl-action">action</span>
                <span>
                  <span className="hl-unrec">please</span> <span className="muted">unrecognized, with a fix hint</span>
                </span>
              </div>
            </div>
            <div className="rail" aria-hidden="true">
              <span className="rail-line" />
              <span className="comet" ref={railRef} />
              <span className="rail-lab">ABI 1.0</span>
            </div>
            <div className="wb-out">
              <div className="pane-h">Web host adapter</div>
              <div className="out-body" role="status" aria-live="polite">
                <div className="stack">
                  <div className={phase === "success" ? "on" : undefined}>
                    {phase === "success" ? <Stdout text={stdout} /> : null}
                  </div>
                </div>
                <div className="state-layer st-loading" aria-hidden="true" inert={phase === "loading" ? undefined : true}>
                  <div className="skel" />
                  <div className="skel" style={{ width: "45%" }} />
                  <p className="muted">Loading the module and checking ABI 1.0.</p>
                </div>
                <div className="state-layer st-error" inert={phase === "error" ? undefined : true}>
                  <p style={{ fontWeight: 650 }}>{problem?.title ?? START_TITLE}</p>
                  <code>{problem?.detail ?? ""}</code>
                  <p className="muted">{problem?.hint ?? HINT}</p>
                  {phase === "error" ? (
                    <button className="btn btn-tonal" type="button" data-retry onClick={() => rerun(moduleId)}>
                      Retry
                    </button>
                  ) : null}
                </div>
              </div>
              <Foot phase={phase} rawBytes={size.rawBytes} gzipBytes={size.gzipBytes} />
              <p className="pq-note">
                <span className="lab">ephemeral keys</span>
                <span data-pq-caveat>{PQ_BROWSER_CAVEAT}</span>
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
};
