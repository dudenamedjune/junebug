import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { DEMO_MODULES, DEMO_ORDER, demoModule, type DemoModuleId } from "../data/modules";
import { cell } from "../host/cell";
import { loadDemoAssets, type DemoAsset } from "../host/metrics";
import { createJunebugHost, runJunebugDemo, type DemoProblem, type DemoResult } from "../host/types";
import { useLive } from "../live";
import { prefersReducedMotion } from "../motion";
import { Icon, WindowDots } from "./Icon";
import { moveTab, useTabMotion } from "./tabs";

type Phase = "loading" | "error" | "empty" | "success";
type Fixture = "loading" | "error" | "empty" | null;
type AssetMap = Readonly<Record<DemoModuleId, Uint8Array | null>>;

const DESIGN_ERROR: DemoProblem = {
  kind: "error",
  title: "The module did not start.",
  detail: "ABI major mismatch: host 1, module 2",
  hint: "This site runs host ABI 1.0. Reload to fetch the current build.",
};

const readFixture = (): Fixture => {
  if (typeof window === "undefined") {
    return null;
  }
  const value = new URLSearchParams(window.location.search).get("state");
  if (value === "loading" || value === "error" || value === "empty") {
    return value;
  }
  return null;
};

const readModule = (): DemoModuleId => {
  if (typeof window === "undefined") {
    return "counter";
  }
  const value = new URLSearchParams(window.location.search).get("module");
  if (value === "words" || value === "hello" || value === "counter") {
    return value;
  }
  return "counter";
};

const assetsFrom = (modules: readonly DemoAsset[]): AssetMap => ({
  counter: modules.find((item) => item.id === "counter")?.bytes ?? null,
  words: modules.find((item) => item.id === "words")?.bytes ?? null,
  hello: modules.find((item) => item.id === "hello")?.bytes ?? null,
});

const phaseOf = (result: DemoResult): Phase => {
  if (result.kind === "success") {
    return "success";
  }
  return "error";
};

const paintTitle = (paints: readonly Uint8Array[]): string | null => {
  const first = paints[0];
  if (first === undefined || first[0] !== 1) {
    return null;
  }
  const text = new TextDecoder().decode(first.subarray(1)).replaceAll("\u0000", "").trim();
  if (text.length === 0 || text.length > 48 || !/^[\p{L}\p{N}\p{P}\p{Z}]+$/u.test(text)) {
    return null;
  }
  return text;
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

const Stdout = ({ lines }: { readonly lines: readonly string[] }) => (
  <div className="stdout">
    {lines.map((line, index) => (
      <span className="o" key={`${line}-${index}`}>
        <span className="pr" aria-hidden="true">
          ›{" "}
        </span>
        {line}
      </span>
    ))}
  </div>
);

const Painted = ({ paints }: { readonly paints: readonly Uint8Array[] }) => {
  const title = paintTitle(paints);
  return (
    <div className="host" data-jb-theme="light" aria-label="Screen painted by the web host">
      {title !== null ? <p className="host-title">{title}</p> : null}
      <p className="host-meta">Painted by the host through jb_paint. Clicks return through jb_event.</p>
    </div>
  );
};

const SuccessBody = ({ result }: { readonly result: DemoResult }) => {
  if (result.kind !== "success") {
    return null;
  }
  return (
    <>
      {result.paints.length > 0 ? <Painted paints={result.paints} /> : null}
      {result.lines.length > 0 ? <Stdout lines={result.lines} /> : null}
    </>
  );
};

const Foot = ({ phase, result }: { readonly phase: Phase; readonly result: DemoResult | null }) => {
  if (phase === "loading") {
    return (
      <div className="out-foot">
        <span>Checking ABI 1.0</span>
      </div>
    );
  }
  if (phase === "empty") {
    return (
      <div className="out-foot">
        <span>Waiting for Run</span>
      </div>
    );
  }
  if (result?.kind === "success" && result.entry === 0) {
    return (
      <div className="out-foot">
        <span className="ok-dot">jb_entry returned 0</span>
        <span>Ran in this tab</span>
        <span>Precompiled at site build, ABI 1.0</span>
      </div>
    );
  }
  return (
    <div className="out-foot">
      <span>The module did not run</span>
    </div>
  );
};

export const Workbench = () => {
  const say = useLive();
  const listRef = useRef<HTMLDivElement>(null);
  const railRef = useRef<HTMLElement>(null);
  const alive = useRef(cell(true));
  const timers = useRef(cell<number | null>(null));
  const [fixture] = useState(readFixture);
  const [moduleId, setModuleId] = useState(readModule);
  const [assets, setAssets] = useState<AssetMap | null>(null);
  const [result, setResult] = useState<DemoResult | null>(fixture === "error" ? DESIGN_ERROR : null);
  const [phase, setPhase] = useState<Phase>(fixture ?? "loading");
  const motion = useTabMotion(listRef, moduleId, "data-module-tab");
  const current = demoModule(moduleId);
  const shown = fixture ?? phase;

  useEffect(() => {
    const live = alive.current;
    return () => {
      live.put(false);
      const pending = timers.current.read();
      if (pending !== null) {
        window.clearTimeout(pending);
      }
    };
  }, []);

  useEffect(() => {
    if (fixture !== null) {
      return undefined;
    }
    loadDemoAssets().then((loaded) => {
      if (!alive.current.read()) {
        return;
      }
      setAssets(assetsFrom(loaded.modules));
    });
    return undefined;
  }, [fixture]);

  const showResult = (id: DemoModuleId, source: AssetMap, announce: boolean) => {
    const next = runJunebugDemo(createJunebugHost("light"), id, source[id]);
    setResult(next);
    setPhase(phaseOf(next));
    if (next.kind === "success") {
      pulseRail(railRef.current);
    }
    if (!announce) {
      return;
    }
    if (next.kind === "success") {
      say(`${id}.wasm ran. jb_entry returned ${next.entry}.`);
      return;
    }
    say(next.title);
  };

  useEffect(() => {
    if (assets === null || fixture !== null) {
      return;
    }
    showResult(moduleId, assets, false);
  }, [assets, fixture, moduleId, say]);

  const runWithLoading = (id: DemoModuleId) => {
    if (assets === null) {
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
        showResult(id, assets, true);
      }, delay),
    );
  };

  const onPick = (id: DemoModuleId) => {
    const pending = timers.current.read();
    if (pending !== null) {
      window.clearTimeout(pending);
      timers.current.put(null);
    }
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

  const problem = result !== null && result.kind !== "success" ? result : null;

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
          data-state={shown}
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
                  <div className={shown === "success" ? "on" : undefined}>
                    <SuccessBody result={result ?? { kind: "unavailable", title: "", detail: "", hint: "" }} />
                  </div>
                </div>
                <div className="state-layer st-loading" aria-hidden="true" inert={shown === "loading" ? undefined : true}>
                  <div className="skel" />
                  <div className="skel" style={{ width: "45%" }} />
                  <p className="muted">Loading the module and checking ABI 1.0.</p>
                </div>
                <div className="state-layer st-error" inert={shown === "error" ? undefined : true}>
                  <p style={{ fontWeight: 650 }}>{problem?.title ?? DESIGN_ERROR.title}</p>
                  <code>{problem?.detail ?? DESIGN_ERROR.detail}</code>
                  <p className="muted">{problem?.hint ?? DESIGN_ERROR.hint}</p>
                </div>
                <div className="state-layer st-empty" inert={shown === "empty" ? undefined : true}>
                  <p className="muted">Press Run to execute the module here.</p>
                </div>
              </div>
              <Foot phase={shown} result={result} />
            </div>
          </div>
        </div>
      </div>
    </section>
  );
};
