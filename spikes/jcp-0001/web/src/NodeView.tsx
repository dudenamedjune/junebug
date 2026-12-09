import type { ReactNode } from "react";
import type { Node } from "./node.ts";

/** Declarative engine plugin: one function from a node kind to a host widget. */
export type Emit<A> = {
  pressing(action: A): void;
  typing(field: string, value: string): void;
  switching(field: string, value: boolean): void;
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
              <button type="button" aria-label={row.title} onClick={() => emit.pressing(row.action)}>
                {row.title}
                <span>{row.subtitle}</span>
              </button>
            </li>
          ))}
        </ul>
      );
    case "button":
      return (
        <button type="button" disabled={!node.enabled} onClick={() => emit.pressing(node.action)}>
          {node.label}
        </button>
      );
    case "field":
      return (
        <input
          aria-label={node.field}
          placeholder={node.hint}
          value={node.value}
          onChange={(event) => emit.typing(node.field, event.target.value)}
        />
      );
    case "picture":
      return <img alt={node.description} src={node.source} />;
    case "gap":
      return <div style={{ height: node.size }} />;
    case "scrolling":
      return (
        <div className="scrolling">
          <NodeView node={node.child} emit={emit} />
        </div>
      );
    case "waiting":
      return <p role="progressbar">{node.text}</p>;
    case "switch":
      return (
        <label>
          <input
            type="checkbox"
            aria-label={node.label}
            checked={node.value}
            onChange={(event) => emit.switching(node.field, event.target.checked)}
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
            emit.pressing(node.action);
          }}
        >
          {node.label}
        </a>
      );
    case "rule":
      return <hr />;
  }
}
