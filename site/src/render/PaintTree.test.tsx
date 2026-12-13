import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { cell } from "../host/cell";
import { NAV_HREFS } from "../host/nav";
import { asActionId, type PaintNode, type Role } from "../host/paint";
import { PaintTree } from "./PaintTree";

afterEach(() => {
  cleanup();
});

const text = (value: string, role: Role): PaintNode => ({ kind: "text", text: value, value, role });

const tree: readonly PaintNode[] = [
  text("Hello", "title"),
  {
    kind: "stack",
    axis: "down",
    children: [
      text("Section", "title"),
      {
        kind: "stack",
        axis: "beside",
        children: [text("Detail", "title")],
      },
    ],
  },
  text("Body copy", "body"),
  text("Label", "label"),
  text("Small", "smallPrint"),
  text("Broken", "error"),
  text("<script>alert(1)</script>", "code"),
  { kind: "button", text: "Run", label: "Run", enabled: true, action: asActionId("demoHello") },
  { kind: "button", text: "Stop", label: "Stop", enabled: false, action: asActionId("demoStop") },
  { kind: "switch", field: "demoWords", value: false, label: "Words", text: "Words" },
  { kind: "switch", field: "themeDark", value: true, label: "Dark", text: "Dark" },
  { kind: "link", text: "Workbench", label: "Workbench", action: asActionId("workbench") },
  { kind: "link", text: "Source", label: "Source", action: asActionId("github") },
  { kind: "link", text: "Mystery", label: "Mystery", action: asActionId("not-a-nav-id") },
  {
    kind: "list",
    rows: [
      { kind: "row", key: "alpha", title: "Alpha", text: "one", subtitle: "first", action: asActionId("demoHello") },
      { kind: "row", key: "beta", title: "Beta", text: "two", subtitle: "second", action: asActionId("") },
    ],
  },
  { kind: "picture", source: "jb-demo:01-hello", description: "Hello demo", text: "Hello demo" },
  { kind: "picture", source: "/diagram.png", description: "Diagram", text: "Diagram" },
  { kind: "gap", size: 12 },
  { kind: "scrolling", child: text("Scroll", "body") },
  { kind: "waiting", text: "Loading" },
  { kind: "field", field: "name", value: "june", hint: "Your name", text: "Name" },
  { kind: "rule" },
];

describe("PaintTree", () => {
  it("maps each kind to an element without a style attribute", () => {
    const { container } = render(<PaintTree nodes={tree} />);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Hello");
    expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Section");
    expect(screen.getByRole("heading", { level: 3 }).textContent).toBe("Detail");
    expect(screen.getByText("Body copy").tagName).toBe("P");
    expect(screen.getByText("Label").tagName).toBe("SPAN");
    expect(screen.getByText("Small").tagName).toBe("SMALL");
    expect(screen.getByRole("alert").textContent).toBe("Broken");
    expect(container.querySelector("pre code")?.textContent).toBe("<script>alert(1)</script>");
    expect(container.querySelector("script")).toBeNull();
    expect(screen.getByRole("button", { name: "Run" }).hasAttribute("disabled")).toBe(false);
    expect(screen.getByRole("button", { name: "Stop" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: "Words" }).getAttribute("aria-pressed")).toBe("false");
    expect(screen.getByRole("button", { name: "Dark" }).getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("link", { name: "Workbench" }).getAttribute("href")).toBe("#workbench");
    expect(screen.getByRole("link", { name: "Source" }).getAttribute("href")).toBe("https://github.com/dudenamedjune/junebug");
    expect(screen.getByText("Mystery").tagName).toBe("SPAN");
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(screen.getByRole("region", { name: "Hello demo" }).getAttribute("data-demo-slot")).toBe("01-hello");
    expect(screen.getByRole("img", { name: "Diagram" }).getAttribute("src")).toBe("/diagram.png");
    expect(container.querySelector(".paint-gap")?.getAttribute("data-size")).toBe("12");
    expect(container.querySelector(".paint-scrolling")).not.toBeNull();
    expect(screen.getByRole("status").textContent).toBe("Loading");
    expect(screen.getByLabelText("name").getAttribute("value")).toBe("june");
    expect(container.querySelector("hr")).not.toBeNull();
    expect(container.querySelector("[style]")).toBeNull();
    expect(NAV_HREFS).toEqual([
      "#workbench",
      "#purity",
      "#why",
      "#adapters",
      "#main",
      "https://github.com/dudenamedjune/junebug",
    ]);
  });

  it("sends a switch field only when it is off, and renders tab semantics", () => {
    const sent = cell<readonly string[]>([]);
    const send = (id: string): void => {
      sent.put([...sent.read(), id]);
    };
    const { rerender } = render(
      <PaintTree
        nodes={[
          { kind: "switch", field: "demoWords", value: false, label: "Words", text: "Words" },
          { kind: "switch", field: "themeDark", value: true, label: "Dark", text: "Dark" },
        ]}
        send={send}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Words" }));
    fireEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(sent.read()).toEqual(["demoWords"]);
    rerender(
      <PaintTree
        choice="tab"
        nodes={[{ kind: "switch", field: "hostTs", value: true, label: "ts", text: "ts" }]}
        send={send}
      />,
    );
    expect(screen.getByRole("tab", { name: "ts" }).getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("tab", { name: "ts" }).getAttribute("data-selected")).toBe("true");
  });
});
