import type { ReactNode } from "react";
import { navHref } from "../host/nav";
import { asActionId, type ActionId, type Axis, type PaintNode, type PaintRow, type Role } from "../host/paint";
import { demoIdFromSource, WorkbenchDemoSlot } from "./slots";
import "./paint.css";

export type Choice = "pressed" | "tab";

type Send = (id: ActionId) => void;

type ViewProps<T extends PaintNode = PaintNode> = {
  readonly node: T;
  readonly depth: number;
  readonly choice: Choice;
  readonly send: Send;
};

type SwitchAttrs = {
  readonly role?: "tab";
  readonly "aria-pressed"?: boolean;
  readonly "aria-selected"?: boolean;
};

const ignoreAction = (id: ActionId): void => {
  void id.length;
};

const choiceOf = (choice: Choice | undefined): Choice => choice ?? "pressed";

const TITLE_TAG: Readonly<Record<number, "h1" | "h2" | "h3">> = {
  0: "h1",
  1: "h2",
};

const titleTag = (depth: number): "h1" | "h2" | "h3" => TITLE_TAG[depth] ?? "h3";

const STACK_CLASS: Readonly<Record<Axis, string>> = {
  down: "paint-stack down",
  beside: "paint-stack beside",
};

const pressedAttrs = (value: boolean): SwitchAttrs => ({ "aria-pressed": value });

const tabAttrs = (value: boolean): SwitchAttrs => ({ role: "tab", "aria-selected": value });

const SWITCH_ATTRS: Readonly<Record<Choice, (value: boolean) => SwitchAttrs>> = {
  pressed: pressedAttrs,
  tab: tabAttrs,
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

const renderTitle = (text: string, depth: number): ReactNode => {
  const Tag = titleTag(depth);
  return <Tag>{text}</Tag>;
};

const TEXT_ROLE: Readonly<Record<Role, (text: string, depth: number) => ReactNode>> = {
  title: renderTitle,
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

const renderText = ({ node, depth }: ViewProps<Extract<PaintNode, { kind: "text" }>>): ReactNode =>
  TEXT_ROLE[node.role](node.text, depth);

const renderStack = ({ node, depth, choice, send }: ViewProps<Extract<PaintNode, { kind: "stack" }>>): ReactNode => (
  <div className={STACK_CLASS[node.axis]}>
    {node.children.map((child, index) => (
      <PaintNodeView
        key={`${child.kind}-${index}`}
        node={child}
        depth={depth + 1}
        choice={choice}
        send={send}
      />
    ))}
  </div>
);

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
        <span>{row.title}</span>
        <span>{row.text}</span>
        <span>{row.subtitle}</span>
        {rowButton(row, send)}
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

const renderSwitch = ({ node, choice, send }: ViewProps<Extract<PaintNode, { kind: "switch" }>>): ReactNode => (
  <button
    type="button"
    data-action={node.field}
    data-selected={selectedMark(node.value)}
    onClick={switchClick(node.field, node.value, send)}
    {...SWITCH_ATTRS[choice](node.value)}
  >
    {node.text}
  </button>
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

const renderScrolling = ({
  node,
  depth,
  choice,
  send,
}: ViewProps<Extract<PaintNode, { kind: "scrolling" }>>): ReactNode => (
  <div className="paint-scrolling">
    <PaintNodeView node={node.child} depth={depth + 1} choice={choice} send={send} />
  </div>
);

const renderWaiting = ({ node }: ViewProps<Extract<PaintNode, { kind: "waiting" }>>): ReactNode => (
  <p role="status">{node.text}</p>
);

const renderField = ({ node }: ViewProps<Extract<PaintNode, { kind: "field" }>>): ReactNode => (
  <label className="paint-field">
    <span>{node.text}</span>
    <input type="text" value={node.value} placeholder={node.hint} aria-label={node.field} readOnly />
  </label>
);

const renderRule = (): ReactNode => <hr />;

const RENDERERS: {
  readonly [K in PaintNode["kind"]]: (props: ViewProps<Extract<PaintNode, { kind: K }>>) => ReactNode;
} = {
  text: renderText,
  stack: renderStack,
  list: renderList,
  button: renderButton,
  link: renderLink,
  switch: renderSwitch,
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

export const PaintTree = ({
  nodes,
  send,
  choice,
}: {
  readonly nodes: readonly PaintNode[];
  readonly send?: Send;
  readonly choice?: Choice;
}) => (
  <div className="paint-root" data-paint-root>
    {nodes.map((node, index) => (
      <PaintNodeView
        key={`${node.kind}-${index}`}
        node={node}
        depth={0}
        choice={choiceOf(choice)}
        send={send ?? ignoreAction}
      />
    ))}
  </div>
);
