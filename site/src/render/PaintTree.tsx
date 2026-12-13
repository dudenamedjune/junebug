import { type KeyboardEvent, type ReactNode } from "react";
import { navHref } from "../host/nav";
import { asActionId, type ActionId, type Axis, type PaintNode, type PaintRow, type Role } from "../host/paint";
import { demoIdFromSource, WorkbenchDemoSlot } from "./slots";
import "./paint.css";

type Send = (id: ActionId) => void;

type SwitchNode = Extract<PaintNode, { kind: "switch" }>;

type Family = "tab" | "toggle" | "theme" | "plain";

type Levels = Readonly<Record<string, 1 | 2 | 3>>;

type ViewProps<T extends PaintNode = PaintNode> = {
  readonly node: T;
  readonly path: string;
  readonly depth: number;
  readonly levels: Levels;
  readonly send: Send;
  readonly landmark: boolean;
};

type Chunk =
  | { readonly kind: "one"; readonly node: PaintNode; readonly index: number }
  | { readonly kind: "tabs"; readonly nodes: readonly SwitchNode[]; readonly index: number }
  | { readonly kind: "toggles"; readonly nodes: readonly SwitchNode[]; readonly index: number }
  | { readonly kind: "theme"; readonly node: SwitchNode; readonly index: number };

const LANDMARK = ["header", "main", "footer"] as const;

type LandmarkTag = (typeof LANDMARK)[number];

const TAGS = { 1: "h1", 2: "h2", 3: "h3" } as const;

const ignoreAction = (id: ActionId): void => {
  void id.length;
};

const STACK_CLASS: Readonly<Record<Axis, string>> = {
  down: "paint-stack down",
  beside: "paint-stack beside",
};

const selectedMark = (value: boolean): "true" | "false" => {
  if (value) {
    return "true";
  }
  return "false";
};

const linkRel = (href: string): "noopener" | undefined => {
  if (href.startsWith("https://")) {
    return "noopener";
  }
  return undefined;
};

const switchClick = (field: string, value: boolean, send: Send): (() => void) => {
  if (value) {
    return () => undefined;
  }
  return () => send(asActionId(field));
};

const buttonClick = (enabled: boolean, action: ActionId, send: Send): (() => void) | undefined => {
  if (!enabled) {
    return undefined;
  }
  return () => send(action);
};

const childPath = (path: string, index: number): string => {
  if (path.length === 0) {
    return String(index);
  }
  return `${path}.${index}`;
};

const familyOf = (field: string): Family => {
  if (field.startsWith("host")) {
    return "tab";
  }
  if (field.startsWith("demo")) {
    return "toggle";
  }
  if (field.startsWith("theme")) {
    return "theme";
  }
  return "plain";
};

const asSwitch = (node: PaintNode): SwitchNode | null => {
  if (node.kind !== "switch") {
    return null;
  }
  return node;
};

const mergeChunk = (chunks: readonly Chunk[], node: SwitchNode, index: number, family: Family): readonly Chunk[] => {
  const last = chunks[chunks.length - 1];
  if (family === "tab" && last?.kind === "tabs") {
    return [...chunks.slice(0, -1), { kind: "tabs", nodes: [...last.nodes, node], index: last.index }];
  }
  if ((family === "toggle" || family === "plain") && last?.kind === "toggles") {
    return [...chunks.slice(0, -1), { kind: "toggles", nodes: [...last.nodes, node], index: last.index }];
  }
  if (family === "tab") {
    return [...chunks, { kind: "tabs", nodes: [node], index }];
  }
  if (family === "theme") {
    return [...chunks, { kind: "theme", node, index }];
  }
  return [...chunks, { kind: "toggles", nodes: [node], index }];
};

const chunkNodes = (nodes: readonly PaintNode[]): readonly Chunk[] =>
  nodes.reduce<readonly Chunk[]>((chunks, node, index) => {
    const choice = asSwitch(node);
    if (choice === null) {
      return [...chunks, { kind: "one", node, index }];
    }
    return mergeChunk(chunks, choice, index, familyOf(choice.field));
  }, []);

type TitleSpot = { readonly path: string; readonly depth: number };

const titlesIn = (node: PaintNode, path: string, depth: number): readonly TitleSpot[] => {
  if (node.kind === "text" && node.role === "title") {
    return [{ path, depth }];
  }
  if (node.kind === "stack") {
    return node.children.flatMap((child, index) => titlesIn(child, childPath(path, index), depth + 1));
  }
  if (node.kind === "scrolling") {
    return titlesIn(node.child, childPath(path, 0), depth + 1);
  }
  return [];
};

const headingLevel = (index: number, depth: number, firstDepth: number): 1 | 2 | 3 => {
  if (index === 0) {
    return 1;
  }
  const steps = Math.max(0, depth - firstDepth);
  if (firstDepth > 0) {
    return steps === 0 ? 2 : 3;
  }
  if (steps <= 1) {
    return 2;
  }
  return 3;
};

const titleLevels = (nodes: readonly PaintNode[]): Levels => {
  const spots = nodes.flatMap((node, index) => titlesIn(node, childPath("", index), 0));
  const firstDepth = spots[0]?.depth ?? 0;
  return Object.fromEntries(spots.map((spot, index) => [spot.path, headingLevel(index, spot.depth, firstDepth)]));
};

const TEXT_BODY: Readonly<Record<Exclude<Role, "title">, (text: string) => ReactNode>> = {
  body: (text) => <p>{text}</p>,
  label: (text) => <span className="label">{text}</span>,
  error: (text) => <p role="alert">{text}</p>,
  smallPrint: (text) => <small>{text}</small>,
  code: (text) => (
    <pre>
      <code>{text}</code>
    </pre>
  ),
};

const renderText = ({ node, path, levels }: ViewProps<Extract<PaintNode, { kind: "text" }>>): ReactNode => {
  if (node.role === "title") {
    const Tag = TAGS[levels[path] ?? 2];
    return <Tag>{node.text}</Tag>;
  }
  return TEXT_BODY[node.role](node.text);
};

const rowBody = (row: PaintRow): string => {
  if (row.text === row.title) {
    return "";
  }
  return row.text;
};

const rowButton = (row: PaintRow, send: Send): ReactNode => {
  if (row.action.length === 0) {
    return null;
  }
  return (
    <button type="button" onClick={() => send(row.action)}>
      {row.title}
    </button>
  );
};

const renderList = ({ node, send }: ViewProps<Extract<PaintNode, { kind: "list" }>>): ReactNode => (
  <ul>
    {node.rows.map((row) => (
      <li key={row.key}>
        {row.action.length === 0 ? <span>{row.title}</span> : null}
        {rowButton(row, send)}
        {rowBody(row).length > 0 ? <span>{rowBody(row)}</span> : null}
        {row.subtitle.length > 0 ? <span>{row.subtitle}</span> : null}
      </li>
    ))}
  </ul>
);

const renderButton = ({ node, send }: ViewProps<Extract<PaintNode, { kind: "button" }>>): ReactNode => (
  <button type="button" disabled={!node.enabled} data-action={node.action} onClick={buttonClick(node.enabled, node.action, send)}>
    {node.text}
  </button>
);

const renderLink = ({ node }: ViewProps<Extract<PaintNode, { kind: "link" }>>): ReactNode => {
  const href = navHref(node.action);
  if (href === null) {
    return <span data-action={node.action}>{node.text}</span>;
  }
  return (
    <a href={href} rel={linkRel(href)} data-action={node.action}>
      {node.text}
    </a>
  );
};

const chosenField = (nodes: readonly SwitchNode[]): string => {
  const selected = nodes.find((node) => node.value);
  return selected?.field ?? nodes[0]?.field ?? "";
};

const tabStop = (field: string, chosen: string): 0 | -1 => {
  if (field === chosen) {
    return 0;
  }
  return -1;
};

const nextTab = (current: number, count: number, key: string): number | null => {
  if (count === 0) {
    return null;
  }
  if (key === "ArrowRight") {
    return (current + 1 + count) % count;
  }
  if (key === "ArrowLeft") {
    return (current - 1 + count) % count;
  }
  if (key === "Home") {
    return 0;
  }
  if (key === "End") {
    return count - 1;
  }
  return null;
};

const focusTab = (list: HTMLElement, index: number): void => {
  const tab = [...list.querySelectorAll<HTMLButtonElement>('[role="tab"]')][index];
  if (tab === undefined) {
    return;
  }
  tab.focus();
};

const onTabKey = (event: KeyboardEvent<HTMLDivElement>, nodes: readonly SwitchNode[], send: Send): void => {
  const index = nextTab(nodes.findIndex((node) => node.value), nodes.length, event.key);
  if (index === null) {
    return;
  }
  const target = nodes[index];
  if (target === undefined) {
    return;
  }
  event.preventDefault();
  focusTab(event.currentTarget, index);
  if (target.value) {
    return;
  }
  send(asActionId(target.field));
};

const switchRole = (family: Family): "tab" | undefined => {
  if (family === "tab") {
    return "tab";
  }
  return undefined;
};

const pressedProp = (family: Family, value: boolean): boolean | undefined => {
  if (family === "tab") {
    return undefined;
  }
  return value;
};

const selectedProp = (family: Family, value: boolean): boolean | undefined => {
  if (family !== "tab") {
    return undefined;
  }
  return value;
};

const controlsFor = (family: Family, field: string): string | undefined => {
  if (family !== "tab") {
    return undefined;
  }
  return `panel-${field}`;
};

const tabIndexOf = (family: Family, stop: 0 | -1): 0 | -1 | undefined => {
  if (family !== "tab") {
    return undefined;
  }
  return stop;
};

const SwitchButton = ({
  node,
  family,
  stop,
  send,
}: {
  readonly node: SwitchNode;
  readonly family: Family;
  readonly stop: 0 | -1;
  readonly send: Send;
}) => (
  <button
    type="button"
    id={family === "tab" ? `tab-${node.field}` : undefined}
    role={switchRole(family)}
    data-action={node.field}
    data-selected={selectedMark(node.value)}
    aria-pressed={pressedProp(family, node.value)}
    aria-selected={selectedProp(family, node.value)}
    aria-controls={controlsFor(family, node.field)}
    tabIndex={tabIndexOf(family, stop)}
    onClick={switchClick(node.field, node.value, send)}
  >
    {node.text}
  </button>
);

const TabList = ({ nodes, send }: { readonly nodes: readonly SwitchNode[]; readonly send: Send }) => {
  const chosen = chosenField(nodes);
  return (
    <div role="tablist" onKeyDown={(event) => onTabKey(event, nodes, send)}>
      {nodes.map((node) => (
        <SwitchButton key={node.field} node={node} family="tab" stop={tabStop(node.field, chosen)} send={send} />
      ))}
    </div>
  );
};

const ToggleGroup = ({ nodes, send }: { readonly nodes: readonly SwitchNode[]; readonly send: Send }) => (
  <div role="group">
    {nodes.map((node) => (
      <SwitchButton key={node.field} node={node} family="toggle" stop={0} send={send} />
    ))}
  </div>
);

const renderPicture = ({ node }: ViewProps<Extract<PaintNode, { kind: "picture" }>>): ReactNode => {
  const id = demoIdFromSource(node.source);
  if (id !== null) {
    return <WorkbenchDemoSlot id={id} description={node.description} />;
  }
  return <img src={node.source} alt={node.description} />;
};

const renderGap = ({ node }: ViewProps<Extract<PaintNode, { kind: "gap" }>>): ReactNode => (
  <div className="paint-gap" data-size={node.size} aria-hidden="true" />
);

const renderWaiting = ({ node }: ViewProps<Extract<PaintNode, { kind: "waiting" }>>): ReactNode => (
  <p role="status">{node.text}</p>
);

const renderField = ({ node }: ViewProps<Extract<PaintNode, { kind: "field" }>>): ReactNode => (
  <label className="paint-field">
    <span>{node.text}</span>
    <input type="text" value={node.value} placeholder={node.hint} readOnly />
  </label>
);

const renderRule = (): ReactNode => <hr />;

const Landmark = ({ tag, children }: { readonly tag: LandmarkTag; readonly children: ReactNode }) => {
  if (tag === "header") {
    return <header>{children}</header>;
  }
  if (tag === "footer") {
    return <footer>{children}</footer>;
  }
  return <main>{children}</main>;
};

const renderLandmarks = (children: readonly PaintNode[], path: string, depth: number, levels: Levels, send: Send): ReactNode => (
  <>
    {children.map((child, index) => {
      const tag = LANDMARK[index];
      if (tag === undefined) {
        return null;
      }
      return (
        <Landmark key={tag} tag={tag}>
          <PaintNodeView
            node={child}
            path={childPath(path, index)}
            depth={depth + 1}
            levels={levels}
            send={send}
            landmark={false}
          />
        </Landmark>
      );
    })}
  </>
);

const renderChunk = (chunk: Chunk, path: string, depth: number, levels: Levels, send: Send): ReactNode => {
  if (chunk.kind === "tabs") {
    return <TabList key={`tabs-${chunk.index}`} nodes={chunk.nodes} send={send} />;
  }
  if (chunk.kind === "toggles") {
    return <ToggleGroup key={`toggles-${chunk.index}`} nodes={chunk.nodes} send={send} />;
  }
  if (chunk.kind === "theme") {
    return <SwitchButton key={`theme-${chunk.index}`} node={chunk.node} family="theme" stop={0} send={send} />;
  }
  return (
    <PaintNodeView
      key={`${chunk.node.kind}-${chunk.index}`}
      node={chunk.node}
      path={childPath(path, chunk.index)}
      depth={depth}
      levels={levels}
      send={send}
      landmark={false}
    />
  );
};

const renderSequence = (nodes: readonly PaintNode[], path: string, depth: number, levels: Levels, send: Send): readonly ReactNode[] =>
  chunkNodes(nodes).map((chunk) => renderChunk(chunk, path, depth, levels, send));

const renderStack = ({ node, path, depth, levels, send, landmark }: ViewProps<Extract<PaintNode, { kind: "stack" }>>): ReactNode => {
  if (landmark && node.children.length !== 3) {
    throw new Error(`paint landmarks need 3 children, received ${node.children.length}`);
  }
  if (landmark) {
    return renderLandmarks(node.children, path, depth, levels, send);
  }
  return <div className={STACK_CLASS[node.axis]}>{renderSequence(node.children, path, depth + 1, levels, send)}</div>;
};

const renderScrolling = ({ node, path, depth, levels, send }: ViewProps<Extract<PaintNode, { kind: "scrolling" }>>): ReactNode => (
  <div className="paint-scrolling" tabIndex={0}>
    <PaintNodeView node={node.child} path={childPath(path, 0)} depth={depth + 1} levels={levels} send={send} landmark={false} />
  </div>
);

const RENDERERS: {
  readonly [K in PaintNode["kind"]]: (props: ViewProps<Extract<PaintNode, { kind: K }>>) => ReactNode;
} = {
  text: renderText,
  stack: renderStack,
  list: renderList,
  button: renderButton,
  link: renderLink,
  switch: ({ node, send }) => <SwitchButton node={node} family={familyOf(node.field)} stop={0} send={send} />,
  picture: renderPicture,
  gap: renderGap,
  scrolling: renderScrolling,
  waiting: renderWaiting,
  field: renderField,
  rule: () => renderRule(),
};

const PaintNodeView = (props: ViewProps): ReactNode => {
  const render = RENDERERS[props.node.kind] as (props: ViewProps) => ReactNode;
  return render(props);
};

const rootMode = (nodes: readonly PaintNode[]): "stack" | "trio" | "flow" => {
  const only = nodes[0];
  if (nodes.length === 1 && only?.kind === "stack") {
    return "stack";
  }
  if (nodes.length === 3) {
    return "trio";
  }
  return "flow";
};

export const PaintTree = ({
  nodes,
  send,
}: {
  readonly nodes: readonly PaintNode[];
  readonly send?: Send;
}) => {
  const levels = titleLevels(nodes);
  const deliver = send ?? ignoreAction;
  const mode = rootMode(nodes);
  if (mode === "trio") {
    return (
      <div className="paint-root" data-paint-root>
        {renderLandmarks(nodes, "", -1, levels, deliver)}
      </div>
    );
  }
  const only = nodes[0];
  if (mode === "stack" && only?.kind === "stack") {
    return (
      <div className="paint-root" data-paint-root>
        <PaintNodeView node={only} path="0" depth={0} levels={levels} send={deliver} landmark />
      </div>
    );
  }
  return (
    <div className="paint-root" data-paint-root>
      {renderSequence(nodes, "", 0, levels, deliver)}
    </div>
  );
};
