import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { DEMO_MODULES, DEMO_ORDER, demoModule, type DemoModuleId } from "../data/modules";
import metrics from "../generated/wasm-metrics.json";
import { cell } from "../host/cell";
import { openRecording, runModule, type JbAbi } from "../host/junebug-host";
import { useLive } from "../live";
import { prefersReducedMotion } from "../motion";
import { Icon, WindowDots } from "./Icon";
import { moveTab, useTabMotion } from "./tabs";

type Phase = "loading" | "error" | "success";

type DemoProblem = {
  readonly title: string;
  readonly detail: string;
  readonly hint: string;
};

type DemoResult =
  | { readonly kind: "success"; readonly stdout: string }
  | { readonly kind: "error"; readonly problem: DemoProblem };

type AssetMap = ReadonlyMap<DemoModuleId, Uint8Array>;

const contract: JbAbi = { major: metrics.abi.major, minor: metrics.abi.minor };

const HINT = "This site runs host ABI 1.0. Reload to fetch the current build.";

const isAbort = (error: unknown): boolean => error instanceof DOMException && error.name === "AbortError";

const problemFrom = (error: unknown): DemoProblem => ({
  title: "The module did not start.",
  detail: error instanceof Error ? error.message : "The module did not start.",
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

const settle = (bytes: Uint8Array): DemoResult => {
  try {
    const recording = openRecording();
    const outcome = runModule(bytes, recording, contract);
    const transcript = recording.transcript();
    if (outcome.status !== 0) {
      return {
        kind: "error",
        problem: {
          title: "The module did not start.",
          detail: transcript.stderr || `status ${outcome.status}`,
          hint: HINT,
        },
      };
    }
    return { kind: "success", stdout: transcript.stdout };
  } catch (error) {
    return { kind: "error", problem: problemFrom(error) };
  }
};

const metricFor = (id: DemoModuleId) => {
  const found = metrics.demos.find((demo) => demo.id === id);
  if (found === undefined) {
    throw new Error(`missing ${id}`);
  }
  return found;
};

const loadAssets = async (signal: AbortSignal): Promise<AssetMap> => {
  const pairs = await Promise.all(
    DEMO_ORDER.map(async (id) => {
      const demo = metricFor(id);
      const response = await fetch(`/${demo.wasmPath}`, { signal });
      if (!response.ok) {
        throw new Error(`missing ${demo.wasmPath}`);
      }
      const bytes = new Uint8Array(await response.arrayBuffer());
      return [id, bytes] as const;
    }),
  );
  return new Map(pairs);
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

const SuccessBody = ({ result }: { readonly result: DemoResult | null }) => {
  if (result === null || result.kind !== "success") {
    return null;
  }
  return <Stdout text={result.stdout} />;
};

const Foot = ({
  phase,
  result,
  rawBytes,
  gzipBytes,
}: {
  readonly phase: Phase;
  readonly result: DemoResult | null;
  readonly rawBytes: number;
  readonly gzipBytes: number;
}) => {
  if (phase === "loading") {
    return (
      <div className="out-foot">
        <span>Checking ABI 1.0</span>
      </div>
    );
  }
  if (result?.kind === "success") {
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
  const alive = useRef(cell(true));
  const timers = useRef(cell<number | null>(null));
  const [moduleId, setModuleId] = useState(readModule);
  const [assets, setAssets] = useState<AssetMap | null>(null);
  const [result, setResult] = useState<DemoResult | null>(null);
  const [phase, setPhase] = useState<Phase>("loading");
  const motion = useTabMotion(listRef, moduleId, "data-module-tab");
  const current = demoModule(moduleId);
  const size = metricFor(moduleId);
  const problem = result !== null && result.kind === "error" ? result.problem : null;

  useEffect(() => {
    const live = alive.current;
    live.put(true);
    const controller = new AbortController();
    loadAssets(controller.signal)
      .then((loaded) => {
        if (!live.read()) {
          return;
        }
        setAssets(loaded);
      })
      .catch((error: unknown) => {
        if (!live.read() || isAbort(error)) {
          return;
        }
        setResult({ kind: "error", problem: problemFrom(error) });
        setPhase("error");
      });
    return () => {
      live.put(false);
      controller.abort();
      const pending = timers.current.read();
      if (pending !== null) {
        window.clearTimeout(pending);
      }
    };
  }, []);

  useEffect(() => {
    if (assets === null) {
      return;
    }
    const bytes = assets.get(moduleId);
    if (bytes === undefined) {
      return;
    }
    const next = settle(bytes);
    setResult(next);
    setPhase(next.kind);
    if (next.kind === "success") {
      pulseRail(railRef.current);
    }
  }, [assets, moduleId]);

  const runWithLoading = (id: DemoModuleId) => {
    const bytes = assets?.get(id);
    if (bytes === undefined) {
      setPhase("loading");
      return;
    }
    const pending = timers.current.read();
    if (pending !== null) {
      window.clearTimeout(pending);
    }
    setPhase("loading");
    const delay = prefersReducedMotion() ? 0 : 260;
    timers.current.put(
      window.setTimeout(() => {
        if (!alive.current.read()) {
          return;
        }
        const next = settle(bytes);
        setResult(next);
        setPhase(next.kind);
        if (next.kind === "success") {
          pulseRail(railRef.current);
          say(`${id}.wasm ran. jb_entry returned 0.`);
          return;
        }
        say(next.problem.title);
      }, delay),
    );
  };

  const onPick = (id: DemoModuleId) => {
    const pending = timers.current.read();
    if (pending !== null) {
      window.clearTimeout(pending);
      timers.current.put(null);
    }
    setPhase("loading");
    setModuleId(id);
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
          <p>Each module was compiled from .jb to .wasm when this site was built. Run executes it here through the web host adapter.</p>
        </div>
        <div
          className="win wb reveal"
          id="workbench"
          data-workbench
          data-state={phase}
          data-module={moduleId}
          data-jb-theme="dark"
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
              <button className="btn btn-text" type="button" data-reset onClick={() => runWithLoading(moduleId)}>
                <Icon name="reset" small />
                Reset
              </button>
              <button className="btn btn-tonal" type="button" data-run onClick={() => runWithLoading(moduleId)}>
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
                      className={module.prose ? `code prose${active ? " on" : ""}` : `code${active ? " on" : ""}`}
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
                    <SuccessBody result={result} />
                  </div>
                </div>
                <div className="state-layer st-loading" aria-hidden="true" inert={phase === "loading" ? undefined : true}>
                  <div className="skel" />
                  <div className="skel" style={{ width: "45%" }} />
                  <p className="muted">Loading the module and checking ABI 1.0.</p>
                </div>
                <div className="state-layer st-error" inert={phase === "error" ? undefined : true}>
                  <p style={{ fontWeight: 650 }}>{problem?.title ?? "The module did not start."}</p>
                  <code>{problem?.detail ?? ""}</code>
                  <p className="muted">{problem?.hint ?? HINT}</p>
                </div>
              </div>
              <Foot phase={phase} result={result} rawBytes={size.rawBytes} gzipBytes={size.gzipBytes} />
            </div>
          </div>
        </div>
      </div>
    </section>
  );
};
