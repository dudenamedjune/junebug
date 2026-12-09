/** Plain view nodes. Twelve kinds, the whole catalog the engines implement. */

export const KINDS = [
  "text",
  "stack",
  "list",
  "button",
  "input",
  "image",
  "space",
  "scroll",
  "busy",
  "toggle",
  "link",
  "divider",
] as const;

export type Kind = (typeof KINDS)[number];
export type Role = "title" | "body" | "label" | "error" | "caption";
export type Axis = "down" | "across";
export type Props = Record<string, string | number | boolean>;

export type Row<A> = { key: string; title: string; subtitle: string; action: A };

export type Node<A> =
  | { kind: "text"; value: string; role: Role }
  | { kind: "stack"; axis: Axis; children: Node<A>[] }
  | { kind: "list"; rows: Row<A>[] }
  | { kind: "button"; label: string; enabled: boolean; action: A }
  | { kind: "input"; field: string; value: string; placeholder: string }
  | { kind: "image"; source: string; description: string }
  | { kind: "space"; size: number }
  | { kind: "scroll"; child: Node<A> }
  | { kind: "busy"; caption: string }
  | { kind: "toggle"; field: string; value: boolean; label: string }
  | { kind: "link"; label: string; action: A }
  | { kind: "divider" };

export type Effect = { kind: "get"; url: string; reply: string };

export type Receipt =
  | { kind: "ok"; reply: string; value: string }
  | { kind: "failed"; reply: string; detail: string };

/** Scalar fields only. Children and actions are not props. */
export function propsOf<A>(node: Node<A>): Props {
  switch (node.kind) {
    case "text":
      return { value: node.value, role: node.role };
    case "stack":
      return { axis: node.axis };
    case "list":
      return { count: node.rows.length };
    case "button":
      return { label: node.label, enabled: node.enabled };
    case "input":
      return { field: node.field, value: node.value, placeholder: node.placeholder };
    case "image":
      return { source: node.source, description: node.description };
    case "space":
      return { size: node.size };
    case "scroll":
      return {};
    case "busy":
      return { caption: node.caption };
    case "toggle":
      return { field: node.field, value: node.value, label: node.label };
    case "link":
      return { label: node.label };
    case "divider":
      return {};
  }
}

export type Slot<A> = { key: string; node: Node<A> };

/** List rows are keyed. Other children are positional. */
export function slotsOf<A>(node: Node<A>): Slot<A>[] {
  switch (node.kind) {
    case "stack":
      return node.children.map((child, index) => ({ key: String(index), node: child }));
    case "scroll":
      return [{ key: "child", node: node.child }];
    case "list":
      return node.rows.map((row) => ({
        key: row.key,
        node: {
          kind: "stack",
          axis: "down",
          children: [
            { kind: "button", label: row.title, enabled: true, action: row.action },
            { kind: "text", value: row.subtitle, role: "caption" },
          ],
        },
      }));
    default:
      return [];
  }
}
