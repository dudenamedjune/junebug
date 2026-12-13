import { describe, expect, it } from "vitest";
import { decodePaint, PaintError, type Role } from "./paint";

const layout = (value: unknown): Uint8Array =>
  Uint8Array.from([0x01, ...new TextEncoder().encode(JSON.stringify(value))]);

const text = (value: string, role: Role) => ({ kind: "text", text: value, value, role });

const chain = (depth: number): unknown => {
  if (depth === 1) {
    return { kind: "rule" };
  }
  return { kind: "stack", axis: "down", children: [chain(depth - 1)] };
};

const rules = (count: number): readonly unknown[] => Array.from({ length: count }, () => ({ kind: "rule" }));

describe("decodePaint", () => {
  it("decodes a valid tree, including code text and a switch", () => {
    const nodes = decodePaint(
      layout([
        {
          kind: "stack",
          axis: "down",
          children: [
            text("Hello", "title"),
            text("let x = 1", "code"),
            { kind: "switch", field: "demoWords", value: true, label: "Words", text: "Words" },
            { kind: "button", text: "Run", label: "Run", enabled: true, action: "demoHello" },
            { kind: "gap", size: 8 },
            { kind: "rule" },
          ],
        },
      ]),
    );
    const root = nodes[0];
    if (root === undefined || root.kind !== "stack") {
      throw new Error("expected a stack");
    }
    expect(root.axis).toBe("down");
    expect(root.children.map((child) => child.kind)).toEqual(["text", "text", "switch", "button", "gap", "rule"]);
    const code = root.children[1];
    const choice = root.children[2];
    if (code === undefined || code.kind !== "text" || choice === undefined || choice.kind !== "switch") {
      throw new Error("expected code text and a switch");
    }
    expect(code.role).toBe("code");
    expect(code.text).toBe("let x = 1");
    expect(choice).toEqual({ kind: "switch", field: "demoWords", value: true, label: "Words", text: "Words" });
  });

  it("reads text from value or label when text is absent", () => {
    const [fromValue] = decodePaint(layout([{ kind: "text", value: "from-value", role: "body" }]));
    const [fromLabel] = decodePaint(layout([{ kind: "button", label: "Go", enabled: true, action: "go" }]));
    if (fromValue === undefined || fromValue.kind !== "text" || fromLabel === undefined || fromLabel.kind !== "button") {
      throw new Error("expected text and button");
    }
    expect(fromValue.text).toBe("from-value");
    expect(fromValue.value).toBe("from-value");
    expect(fromLabel.text).toBe("Go");
    expect(fromLabel.label).toBe("Go");
  });

  it("rejects a bad layout byte", () => {
    expect(() => decodePaint(Uint8Array.from([0x02, 0x5b, 0x5d]))).toThrow(PaintError);
    expect(() => decodePaint(Uint8Array.from([0x02, 0x5b, 0x5d]))).toThrow(/layout 1/);
  });

  it("rejects truncated json", () => {
    expect(() => decodePaint(Uint8Array.from([0x01, 0x7b]))).toThrow(PaintError);
  });

  it("rejects an unknown kind", () => {
    expect(() => decodePaint(layout([{ kind: "nope" }]))).toThrow(/unknown paint kind nope/);
  });

  it("rejects nesting deeper than 32 and accepts 32", () => {
    expect(decodePaint(layout([chain(32)])).length).toBe(1);
    expect(() => decodePaint(layout([chain(33)]))).toThrow(/deeper than 32/);
  });

  it("rejects more than 4096 nodes and accepts 4096", () => {
    expect(decodePaint(layout(rules(4096))).length).toBe(4096);
    expect(() => decodePaint(layout(rules(4097)))).toThrow(/4096/);
  });
});
