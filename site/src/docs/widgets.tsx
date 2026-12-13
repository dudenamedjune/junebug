import { useState } from "react";
import { openRecording, runModule, startSession } from "../host/junebug-host";
import { readCounterState } from "../host/state";
import { DEMO_WASM_URL } from "../wasm/urls";
import { GROUND_TRUTH_COMMIT } from "./facts";
import { DocIcon, type DocIconName } from "./icons";
import { CAPABILITIES, type AdapterRow, type Capability, type DemoId, type Tone, type Widget } from "./spec";

const TONE_LABEL: Readonly<Record<Tone, string>> = { info: "Info", caveat: "Caveat", refusal: "Refusal" };
const TONE_ICON: Readonly<Record<Tone, DocIconName>> = { info: "info", caveat: "warning", refusal: "block" };

const labelFor = (count: number): string => {
  if (count < 0) {
    return "below zero";
  }
  return "ok";
};

const blobHref = (cite: string): string => {
  if (cite.startsWith("https://") || cite.startsWith("http://")) {
    return cite;
  }
  return `https://github.com/dudenamedjune/junebug/blob/${GROUND_TRUTH_COMMIT}/${cite}`;
};

const runPrint = async (bytes: Uint8Array): Promise<string> => {
  const recording = openRecording();
  const outcome = await runModule(bytes, recording);
  const transcript = recording.transcript();
  if (outcome.status !== 0) {
    return transcript.stderr.length > 0 ? transcript.stderr : `jb_entry returned ${outcome.status}`;
  }
  return transcript.stdout;
};

const runCounter = async (bytes: Uint8Array): Promise<string> => {
  const recording = openRecording();
  const session = await startSession(bytes, recording);
  const snap = session.snapshot();
  if (session.status !== 0 || snap === null) {
    return `jb_entry returned ${session.status}`;
  }
  const state = readCounterState(snap.value);
  return `count ${state.count} (step ${state.step}, ${labelFor(state.count)})`;
};

const runDemo = async (demo: DemoId, signal: AbortSignal): Promise<string> => {
  const response = await fetch(DEMO_WASM_URL[demo], { signal });
  if (!response.ok) {
    return `missing ${demo}.wasm (${response.status})`;
  }
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (demo === "05-counter") {
    return runCounter(bytes);
  }
  return runPrint(bytes);
};

const CopyButton = ({ label, text }: { readonly label: string; readonly text: string }) => {
  const [done, setDone] = useState(false);
  const onCopy = (): void => {
    const clip = navigator.clipboard;
    if (clip === undefined) {
      return;
    }
    void clip.writeText(text).then(
      () => {
        setDone(true);
        window.setTimeout(() => setDone(false), 1600);
      },
      () => setDone(false),
    );
  };
  return (
    <button className={done ? "copy done" : "copy"} type="button" aria-live="polite" aria-label={done ? "Copied" : label} onClick={onCopy}>
      <DocIcon name="copy" mark="c-copy" />
      <DocIcon name="check" mark="c-check" />
    </button>
  );
};

const CommandBlock = ({ name, text }: { readonly name: string; readonly text: string }) => (
  <div>
    <span className="field-label">Build command</span>
    <div className="win">
      <div className="cmd">
        <span className="prompt" aria-hidden="true">
          $
        </span>
        <pre tabIndex={0} role="region" aria-label={name}>
          <code>{text}</code>
        </pre>
        <CopyButton label="Copy build command" text={text} />
      </div>
    </div>
  </div>
);

const Lines = ({ label, text }: { readonly label: string; readonly text: string }) => (
  <pre className="code" tabIndex={0} role="region" aria-label={label}>
    {text.split("\n").map((line, index) => (
      <span className="ln" key={`${index}-${line}`}>
        {line.length === 0 ? " " : line}
      </span>
    ))}
  </pre>
);

const CalloutView = ({ widget }: { readonly widget: Extract<Widget, { kind: "Callout" }> }) => (
  <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} data-tone={widget.tone} aria-labelledby={`${widget.id}-title`}>
    <h2 id={`${widget.id}-title`}>{widget.title}</h2>
    <div className="callout" role="note">
      <p className="callout-label">
        <DocIcon name={TONE_ICON[widget.tone]} />
        <span>{TONE_LABEL[widget.tone]}</span>
      </p>
      <p>{widget.body}</p>
      {widget.cites.length === 0 ? null : (
        <div className="cites">
          <p className="cites-label" id={`${widget.id}-src`}>
            Sources
          </p>
          <ul aria-labelledby={`${widget.id}-src`}>
            {widget.cites.map((cite, index) => (
              <li key={`${cite}-${index}`}>
                <a href={blobHref(cite)}>{cite}</a>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  </article>
);

const SpecView = ({ widget }: { readonly widget: Extract<Widget, { kind: "SpecReference" }> }) => {
  const href = blobHref(widget.file);
  const heading = widget.section.length === 0 ? widget.file : `From ${widget.file} ${widget.section}`;
  return (
    <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} aria-labelledby={`${widget.id}-title`}>
      <h2 id={`${widget.id}-title`}>{heading}</h2>
      <figure className="spec-ref">
        <blockquote cite={href}>
          <p>{widget.quote}</p>
        </blockquote>
        <figcaption>
          <a href={href}>{widget.section.length === 0 ? widget.file : `${widget.file} ${widget.section}`}</a>
        </figcaption>
      </figure>
    </article>
  );
};

type RunPhase =
  | { readonly kind: "idle" }
  | { readonly kind: "running" }
  | { readonly kind: "ok"; readonly text: string }
  | { readonly kind: "error"; readonly text: string };

const runLabel = (phase: RunPhase, demo: DemoId): string => {
  if (phase.kind === "running") {
    return "Running";
  }
  if (phase.kind === "error") {
    return `Retry ${demo}.wasm`;
  }
  return `Run ${demo}.wasm`;
};

const WasmView = ({ widget }: { readonly widget: Extract<Widget, { kind: "WasmDemo" }> }) => {
  const [phase, setPhase] = useState<RunPhase>({ kind: "idle" });
  const onRun = (): void => {
    if (phase.kind === "running") {
      return;
    }
    const controller = new AbortController();
    setPhase({ kind: "running" });
    void runDemo(widget.demo, controller.signal).then(
      (text) => {
        const matches = text.replace(/\s+$/u, "") === widget.expect;
        if (matches) {
          setPhase({ kind: "ok", text });
          return;
        }
        setPhase({ kind: "error", text });
      },
      (error: unknown) => setPhase({ kind: "error", text: error instanceof Error ? error.message : "The module did not start." }),
    );
  };
  return (
    <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} data-demo={widget.demo} aria-labelledby={`${widget.id}-title`}>
      <h2 id={`${widget.id}-title`}>Live: {widget.demo}.wasm</h2>
      <CommandBlock name={`Build command for ${widget.demo}`} text={widget.command} />
      <p className="meta">
        Expected line: <code>{widget.expect}</code>
      </p>
      <div className="docs-actions">
        <button className="btn btn-tonal" type="button" data-docs-run={widget.demo} aria-busy={phase.kind === "running"} onClick={onRun}>
          <DocIcon name={phase.kind === "error" ? "refresh" : "play"} />
          <span>{runLabel(phase, widget.demo)}</span>
        </button>
      </div>
      {phase.kind === "idle" ? null : (
        <div className="runout">
          <p aria-live="polite">
            {phase.kind === "running" ? "Running." : phase.kind === "ok" ? "Exit status 0. Output matches expected.txt." : `Could not run the module: ${phase.text}`}
          </p>
          {phase.kind === "running" ? null : (
            <pre className="stdout" tabIndex={0} role="region" aria-label={`${widget.demo} live output`} data-docs-output={widget.demo}>
              <code>{phase.text}</code>
            </pre>
          )}
        </div>
      )}
    </article>
  );
};

const BagView = ({ widget }: { readonly widget: Extract<Widget, { kind: "CapabilityBagInspector" }> }) => {
  const [pressed, setPressed] = useState<readonly Capability[]>(widget.capabilities);
  const onToggle = (name: Capability): void => {
    const next = pressed.includes(name) ? pressed.filter((item) => item !== name) : [...pressed, name];
    setPressed(next);
  };
  return (
    <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} data-abi={`${widget.abiMajor}.${widget.abiMinor}`} aria-labelledby={`${widget.id}-title`}>
      <h2 id={`${widget.id}-title`}>Capability bag</h2>
      <p className="meta">
        ABI {widget.abiMajor}.{widget.abiMinor}. {widget.demo}. {widget.capabilities.join(", ")}.
      </p>
      <ul className="bag-list">
        {CAPABILITIES.map((name) => (
          <li key={name}>
            <button className="chip" type="button" aria-pressed={pressed.includes(name)} onClick={() => onToggle(name)}>
              {name}
            </button>
          </li>
        ))}
      </ul>
    </article>
  );
};

const DiagnosticView = ({ widget }: { readonly widget: Extract<Widget, { kind: "DiagnosticExplainer" }> }) => {
  const [panel, setPanel] = useState<"bad" | "fixed">("bad");
  const text = panel === "fixed" ? widget.fixed : widget.bad;
  const emptyFix = panel === "fixed" && widget.fixed.trim().length === 0;
  return (
    <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} aria-labelledby={`${widget.id}-title`}>
      <h2 id={`${widget.id}-title`}>
        {widget.code}. {widget.summary}
      </h2>
      <fieldset className="sbtn-field">
        <legend>Example</legend>
        <div className="sbtn-group">
          <label className="sbtn-item">
            <input className="sbtn-input" type="radio" name={`fix-${widget.id}`} checked={panel === "bad"} onChange={() => setPanel("bad")} />
            <span className="sbtn plain">
              Rejected
              <DocIcon name="check" />
            </span>
          </label>
          <label className="sbtn-item">
            <input className="sbtn-input" type="radio" name={`fix-${widget.id}`} checked={panel === "fixed"} onChange={() => setPanel("fixed")} />
            <span className="sbtn plain">
              Fixed
              <DocIcon name="check" />
            </span>
          </label>
        </div>
      </fieldset>
      {emptyFix ? <p>The repo attaches no mechanical fix for {widget.code}.</p> : <Lines label={`${widget.code} ${panel} example`} text={text} />}
      <p className="meta">
        <a href={blobHref(widget.source)}>{widget.source}</a>
      </p>
    </article>
  );
};

const adapterNote = (row: AdapterRow): string => {
  if (row.lang === "swift" || row.lang === "kt") {
    return "not run: JunebugHost.swift checks ABI 2.0 in source and was not executed";
  }
  return row.platform;
};

const RecipeView = ({ widget }: { readonly widget: Extract<Widget, { kind: "AdapterRecipeDiff" }> }) => {
  const [index, setIndex] = useState(0);
  const row = widget.rows[index] ?? widget.rows[0] ?? null;
  return (
    <article className="widget card" data-widget={widget.kind} data-widget-kind={widget.kind} aria-labelledby={`${widget.id}-title`}>
      <h2 id={`${widget.id}-title`}>Host adapters</h2>
      {row === null ? null : (
        <div>
          <fieldset className="sbtn-field">
            <legend>Language</legend>
            <div className="sbtn-group">
              {widget.rows.map((item, itemIndex) => (
                <label className="sbtn-item" key={`${item.lang}-${item.command}-${itemIndex}`}>
                  <input
                    className="sbtn-input"
                    type="radio"
                    name={`lang-${widget.id}`}
                    checked={itemIndex === (widget.rows[index] === undefined ? 0 : index)}
                    onChange={() => setIndex(itemIndex)}
                  />
                  <span className="sbtn">
                    {item.lang}
                    <DocIcon name="check" />
                  </span>
                </label>
              ))}
            </div>
          </fieldset>
          <p className="ad-line">
            <span className={row.status === "verified" ? "badge ok" : "badge em"}>
              {row.status === "verified" ? `Verified on ${row.platform}` : "Emitted, not executed"}
            </span>
          </p>
          <CommandBlock name={`Build command for ${row.lang}`} text={row.command} />
          <p className="meta">{adapterNote(row)}</p>
        </div>
      )}
    </article>
  );
};

export const WidgetView = ({ widget }: { readonly widget: Widget }) => {
  if (widget.kind === "Callout") {
    return <CalloutView widget={widget} />;
  }
  if (widget.kind === "SpecReference") {
    return <SpecView widget={widget} />;
  }
  if (widget.kind === "WasmDemo") {
    return <WasmView widget={widget} />;
  }
  if (widget.kind === "CapabilityBagInspector") {
    return <BagView widget={widget} />;
  }
  if (widget.kind === "DiagnosticExplainer") {
    return <DiagnosticView widget={widget} />;
  }
  return <RecipeView widget={widget} />;
};
