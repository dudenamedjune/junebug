import { useRef, type KeyboardEvent } from "react";
import { ADAPTERS, HOST_IDS, type HostId } from "../data/adapters";
import { comment, literal, name, plain, stem, type CodeLine } from "../data/marks";
import { BoundaryDiagram } from "./BoundaryDiagram";
import { CodeBlock } from "./CodeBlock";
import { CopyButton } from "./CopyButton";
import { Icon } from "./Icon";
import { at } from "./style";
import { moveTab, useTabMotion } from "./tabs";

const bagLines: readonly CodeLine[] = [
  [stem("const"), plain(" "), name("bag"), plain(" = capabilityBag();   "), comment("// ui, log, random")],
  [plain("execute("), name("bytes"), plain(", "), name("bag"), plain(");           "), comment("// throws ABI_MISMATCH if major is not 1")],
];

const tokenLines: readonly CodeLine[] = [
  [stem("[data-jb-theme]"), plain(" {")],
  [plain("  "), name("--jb-host-accent"), plain(":  "), literal("var(--md-sys-color-primary)"), plain(";")],
  [plain("  "), name("--jb-host-surface"), plain(": "), literal("var(--md-sys-color-surface)"), plain(";")],
  [plain("  "), name("--jb-host-corner"), plain(":  "), literal("var(--md-sys-shape-corner-medium)"), plain(";")],
  [plain("  "), name("--jb-host-role-error-color"), plain(": "), literal("var(--md-sys-color-error)"), plain(";")],
  [plain("}")],
];

const Detail = ({ parts }: { readonly parts: readonly { readonly kind: "text" | "code"; readonly text: string }[] }) => (
  <p className="ad-meta">
    {parts.map((part, index) =>
      part.kind === "code" ? (
        <code className="inline" key={`${part.text}-${index}`}>
          {part.text}
        </code>
      ) : (
        <span key={`${part.text}-${index}`}>{part.text}</span>
      ),
    )}
  </p>
);

export const Adapters = ({
  selectedHost,
  onSelectHost,
}: {
  readonly selectedHost: HostId;
  readonly onSelectHost: (id: HostId) => void;
}) => {
  const listRef = useRef<HTMLDivElement>(null);
  const motion = useTabMotion(listRef, selectedHost, "data-host");
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const next = moveTab(HOST_IDS, selectedHost, event.key);
    if (next === null) {
      return;
    }
    event.preventDefault();
    onSelectHost(next);
    listRef.current?.querySelector<HTMLButtonElement>(`[data-host="${next}"]`)?.focus();
  };
  return (
    <section className="sec" id="adapters" aria-labelledby="ad-h">
      <div className="wrap">
        <div className="sec-head reveal">
          <span className="kicker">Adapters</span>
          <h2 className="h-sec" id="ad-h">
            One module. Five host bindings.
          </h2>
          <p>Pick a stack to see its build command, its binding file, and what has run on a real runner.</p>
        </div>
        <div className="card bd-card reveal">
          <BoundaryDiagram id="bd-adapters" variant="adapters" selectedHost={selectedHost} />
        </div>
        <div className="ad-grid">
          <div className="card reveal" data-adapters style={{ padding: 0, overflow: "hidden" }}>
            <div
              className="tabs ad-tabs"
              role="tablist"
              aria-label="Host stack"
              ref={listRef}
              onKeyDown={onKeyDown}
            >
              {ADAPTERS.map((adapter) => {
                const selected = adapter.id === selectedHost;
                return (
                  <button
                    role="tab"
                    id={`t-${adapter.id}`}
                    data-host={adapter.id}
                    aria-controls={`p-${adapter.id}`}
                    aria-selected={selected}
                    tabIndex={selected ? 0 : -1}
                    type="button"
                    key={adapter.id}
                    onClick={() => onSelectHost(adapter.id)}
                  >
                    {adapter.id}
                  </button>
                );
              })}
              <span className="tab-ind" aria-hidden="true" style={motion} />
            </div>
            <div className="stack">
              {ADAPTERS.map((adapter) => {
                const selected = adapter.id === selectedHost;
                return (
                  <div
                    className={selected ? "ad-panel on" : "ad-panel"}
                    role="tabpanel"
                    id={`p-${adapter.id}`}
                    aria-labelledby={`t-${adapter.id}`}
                    key={adapter.id}
                    inert={selected ? undefined : true}
                  >
                    <div className="ad-status">
                      <span className={adapter.status === "verified" ? "badge ok" : "badge em"}>
                        <Icon name={adapter.status === "verified" ? "check" : "clock"} small />
                        {adapter.badge}
                      </span>
                      <span className="ad-meta">
                        Binding file <code className="inline">{adapter.bindingFile}</code>
                      </span>
                    </div>
                    <div className="win cmd-win" data-jb-theme="dark">
                      <div className="cmd">
                        <span className="prompt" aria-hidden="true">$</span>
                        <code tabIndex={0}>{adapter.command}</code>
                        <CopyButton text={adapter.command} />
                      </div>
                    </div>
                    <Detail parts={adapter.detail} />
                  </div>
                );
              })}
            </div>
            <div style={{ padding: "0 20px 8px" }}>
              <a className="link" href="https://github.com/dudenamedjune/junebug/tree/main/hosts" rel="noopener">
                Browse the host adapters on GitHub
                <Icon name="arrow" small />
              </a>
            </div>
          </div>
          <div className="side-stack reveal" style={at(1)}>
            <div className="win" data-jb-theme="dark">
              <div className="win-bar sm">
                <span className="dots" aria-hidden="true"><i /><i /><i /></span>
                <span className="file">hosts/web, capability bag</span>
              </div>
              <CodeBlock lines={bagLines} label="Web host capability bag" />
            </div>
            <div className="win" data-jb-theme="dark">
              <div className="win-bar sm">
                <span className="dots" aria-hidden="true"><i /><i /><i /></span>
                <span className="file">CSS tokens, host layer only</span>
              </div>
              <CodeBlock lines={tokenLines} label="Host CSS tokens" />
            </div>
            <p>
              A federated micro-frontend overrides <code className="inline">--jb-host-*</code> on its own mount. No CSS crosses the .wasm boundary.
            </p>
          </div>
        </div>
      </div>
    </section>
  );
};
