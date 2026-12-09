/** Plain view nodes. Twelve kinds, the whole catalog the engines implement. */

export const KINDS = [
  "text",
  "stack",
  "list",
  "button",
  "field",
  "picture",
  "gap",
  "scrolling",
  "waiting",
  "switch",
  "link",
  "rule",
] as const;

export type Kind = (typeof KINDS)[number];
export type Role = "title" | "body" | "label" | "error" | "smallPrint";
export type Axis = "down" | "beside";
export type Props = Record<string, string | number | boolean>;

export type Row<A> = { key: string; title: string; subtitle: string; action: A };

export type Node<A> =
  | { kind: "text"; value: string; role: Role }
  | { kind: "stack"; axis: Axis; children: Node<A>[] }
  | { kind: "list"; rows: Row<A>[] }
  | { kind: "button"; label: string; enabled: boolean; action: A }
  | { kind: "field"; field: string; value: string; hint: string }
  | { kind: "picture"; source: string; description: string }
  | { kind: "gap"; size: number }
  | { kind: "scrolling"; child: Node<A> }
  | { kind: "waiting"; text: string }
  | { kind: "switch"; field: string; value: boolean; label: string }
  | { kind: "link"; label: string; action: A }
  | { kind: "rule" };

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
    case "field":
      return { field: node.field, value: node.value, hint: node.hint };
    case "picture":
      return { source: node.source, description: node.description };
    case "gap":
      return { size: node.size };
    case "scrolling":
      return {};
    case "waiting":
      return { text: node.text };
    case "switch":
      return { field: node.field, value: node.value, label: node.label };
    case "link":
      return { label: node.label };
    case "rule":
      return {};
  }
}

export type Slot<A> = { key: string; node: Node<A> };

/** List rows are keyed. Other children are positional. */
export function slotsOf<A>(node: Node<A>): Slot<A>[] {
  switch (node.kind) {
    case "stack":
      return node.children.map((child, index) => ({ key: String(index), node: child }));
    case "scrolling":
      return [{ key: "child", node: node.child }];
    case "list":
      return node.rows.map((row) => ({
        key: row.key,
        node: {
          kind: "stack",
          axis: "down",
          children: [
            { kind: "button", label: row.title, enabled: true, action: row.action },
            { kind: "text", value: row.subtitle, role: "smallPrint" },
          ],
        },
      }));
    default:
      return [];
  }
}
