import type { ReactNode } from "react";
import type { Node } from "./node.ts";

/** Declarative engine plugin: one function from a node kind to a host widget. */
export type Emit<A> = {
  press(action: A): void;
  edit(field: string, value: string): void;
  toggle(field: string, value: boolean): void;
};

export function NodeView<A>({ node, emit }: { node: Node<A>; emit: Emit<A> }): ReactNode {
  switch (node.kind) {
    case "text":
      if (node.value === "") return null;
      if (node.role === "title") return <h1>{node.value}</h1>;
      if (node.role === "error") return <p role="alert">{node.value}</p>;
      return <p>{node.value}</p>;
    case "stack":
      return (
        <div className={node.axis}>
          {node.children.map((child, index) => (
            <NodeView key={index} node={child} emit={emit} />
          ))}
        </div>
      );
    case "list":
      return (
        <ul>
          {node.rows.map((row) => (
            <li key={row.key}>
              <button type="button" aria-label={row.title} onClick={() => emit.press(row.action)}>
                {row.title}
                <span>{row.subtitle}</span>
              </button>
            </li>
          ))}
        </ul>
      );
    case "button":
      return (
        <button type="button" disabled={!node.enabled} onClick={() => emit.press(node.action)}>
          {node.label}
        </button>
      );
    case "input":
      return (
        <input
          aria-label={node.field}
          placeholder={node.placeholder}
          value={node.value}
          onChange={(event) => emit.edit(node.field, event.target.value)}
        />
      );
    case "image":
      return <img alt={node.description} src={node.source} />;
    case "space":
      return <div style={{ height: node.size }} />;
    case "scroll":
      return (
        <div className="scroll">
          <NodeView node={node.child} emit={emit} />
        </div>
      );
    case "busy":
      return <p role="progressbar">{node.caption}</p>;
    case "toggle":
      return (
        <label>
          <input
            type="checkbox"
            aria-label={node.label}
            checked={node.value}
            onChange={(event) => emit.toggle(node.field, event.target.checked)}
          />
          {node.label}
        </label>
      );
    case "link":
      return (
        <a
          href="#search"
          onClick={(event) => {
            event.preventDefault();
            emit.press(node.action);
          }}
        >
          {node.label}
        </a>
      );
    case "divider":
      return <hr />;
  }
}
