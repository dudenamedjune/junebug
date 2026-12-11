import { propsOf, slotsOf, type Kind, type Node, type Props } from "./node.ts";

/**
 * Imperative adapter at the boundary. Compose's Applier (down/up/insert/remove/move)
 * plus the create/update pair from react-reconciler's host config.
 *
 * move(from, to, count) removes count children at `from`, then inserts them
 * so the first one lands at `to` in the list after the removal.
 */
export interface Applier<N> {
  create(kind: Kind, props: Props): N;
  update(node: N, props: Props): void;
  down(node: N): void;
  up(): void;
  insert(index: number, child: N): void;
  remove(index: number, count: number): void;
  move(from: number, to: number, count: number): void;
}

type Host<N, A> = { key: string; node: Node<A>; host: N; children: Host<N, A>[] };

export function mount<N, A>(applier: Applier<N>, node: Node<A>, index: number): Host<N, A> {
  const host = applier.create(node.kind, propsOf(node));
  applier.insert(index, host);
  const children = mountChildren(applier, host, slotsOf(node));
  return { key: "", node, host, children };
}

function mountChildren<N, A>(applier: Applier<N>, parent: N, slots: { key: string; node: Node<A> }[]): Host<N, A>[] {
  applier.down(parent);
  const children = slots.map((slot, index) => {
    const hosted = mount(applier, slot.node, index);
    hosted.key = slot.key;
    return hosted;
  });
  applier.up();
  return children;
}

export function reconcile<N, A>(applier: Applier<N>, prev: Host<N, A>, next: Node<A>): Host<N, A> {
  if (prev.node.kind !== next.kind) {
    throw new Error("reconcile replaces a node only as a child");
  }
  const before = propsOf(prev.node);
  const after = propsOf(next);
  if (JSON.stringify(before) !== JSON.stringify(after)) applier.update(prev.host, after);
  const children = reconcileChildren(applier, prev.host, prev.children, slotsOf(next));
  return { key: prev.key, node: next, host: prev.host, children };
}

function reconcileChildren<N, A>(
  applier: Applier<N>,
  parent: N,
  prev: Host<N, A>[],
  next: { key: string; node: Node<A> }[],
): Host<N, A>[] {
  applier.down(parent);
  const nextKeys = new Set(next.map((slot) => slot.key));
  const pool = prev.filter((child) => nextKeys.has(child.key));
  for (let index = prev.length - 1; index >= 0; index -= 1) {
    if (!nextKeys.has(prev[index].key)) applier.remove(index, 1);
  }
  const result: Host<N, A>[] = [];
  for (let index = 0; index < next.length; index += 1) {
    const slot = next[index];
    if (pool[index] && pool[index].key === slot.key && pool[index].node.kind !== slot.node.kind) {
      applier.remove(index, 1);
      pool.splice(index, 1);
      const hosted = mount(applier, slot.node, index);
      hosted.key = slot.key;
      pool.splice(index, 0, hosted);
      result.push(hosted);
      continue;
    }
    if (pool[index] && pool[index].key === slot.key && pool[index].node.kind === slot.node.kind) {
      result.push(reconcile(applier, pool[index], slot.node));
      continue;
    }
    const from = pool.findIndex((child) => child.key === slot.key);
    if (from === -1 || pool[from].node.kind !== slot.node.kind) {
      const hosted = mount(applier, slot.node, index);
      hosted.key = slot.key;
      pool.splice(index, 0, hosted);
      result.push(hosted);
      continue;
    }
    applier.move(from, index, 1);
    const [moved] = pool.splice(from, 1);
    pool.splice(index, 0, moved);
    result.push(reconcile(applier, moved, slot.node));
  }
  applier.up();
  return result;
}

export type Recorded = { kind: Kind; props: Props; children: Recorded[] };

export class Recording implements Applier<Recorded> {
  readonly root: Recorded = { kind: "stack", props: { axis: "down" }, children: [] };
  readonly ops: string[] = [];
  private stack: Recorded[] = [this.root];

  create(kind: Kind, props: Props): Recorded {
    this.ops.push(`create ${kind}`);
    return { kind, props: { ...props }, children: [] };
  }

  update(node: Recorded, props: Props): void {
    node.props = { ...props };
    this.ops.push(`update ${node.kind}`);
  }

  down(node: Recorded): void {
    this.stack.push(node);
  }

  up(): void {
    this.stack.pop();
  }

  insert(index: number, child: Recorded): void {
    this.stack.at(-1)!.children.splice(index, 0, child);
    this.ops.push(`insert ${child.kind}@${index}`);
  }

  remove(index: number, count: number): void {
    this.stack.at(-1)!.children.splice(index, count);
    this.ops.push(`remove ${index}x${count}`);
  }

  move(from: number, to: number, count: number): void {
    const parent = this.stack.at(-1)!;
    const moved = parent.children.splice(from, count);
    parent.children.splice(to, 0, ...moved);
    this.ops.push(`move ${from}->${to}x${count}`);
  }
}
