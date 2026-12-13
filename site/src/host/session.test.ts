import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { withAbiSection } from "./abi";
import { cell } from "./cell";
import { JbAbiError, openRecording, startSession, type WasmLoader } from "./junebug-host";
import { asActionId, type PaintNode } from "./paint";
import { SCREEN_EVENT_CAP, screenModule } from "./screen-fixture";

const hello = (): Uint8Array =>
  Uint8Array.from(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../wasm/01-hello.wasm")));

const blockedLoader = (): { readonly loader: WasmLoader; readonly notes: ReturnType<typeof cell<readonly string[]>> } => {
  const notes = cell<readonly string[]>([]);
  const loader: WasmLoader = {
    compile: () => {
      notes.put([...notes.read(), "compile"]);
      return Promise.reject(new Error("compiled"));
    },
    instantiate: () => {
      notes.put([...notes.read(), "instantiate"]);
      throw new Error("instantiated");
    },
  };
  return { loader, notes };
};

const titleOf = (nodes: readonly PaintNode[]): string => {
  const node = nodes[0];
  if (node === undefined || node.kind !== "text") {
    throw new Error("expected a title");
  }
  return node.text;
};

describe("startSession", () => {
  it("paints once, dispatches a known id, and leaves an unknown id unchanged", async () => {
    const session = await startSession(screenModule(), openRecording());
    expect(session.status).toBe(0);
    expect(session.paints().map(titleOf)).toEqual(["ready"]);
    expect(titleOf(session.send(asActionId("nope")))).toBe("ready");
    expect(session.paints().map(titleOf)).toEqual(["ready", "ready"]);
    expect(titleOf(session.send(asActionId("ping")))).toBe("pong");
    expect(session.paints().map(titleOf)).toEqual(["ready", "ready", "pong"]);
  });

  it("refuses an oversized envelope before jb_event", async () => {
    const session = await startSession(screenModule(), openRecording());
    const huge = asActionId("x".repeat(SCREEN_EVENT_CAP));
    expect(() => session.send(huge)).toThrow(`event exceeds jb_event_buf_cap ${SCREEN_EVENT_CAP}`);
    expect(session.paints().map(titleOf)).toEqual(["ready"]);
    expect(titleOf(session.send(asActionId("ping")))).toBe("pong");
  });

  it("rejects a 1.0 demo, major 2, and minor 2 before instantiation", async () => {
    const gate = blockedLoader();
    await expect(startSession(hello(), openRecording(), gate.loader)).rejects.toThrow(/requires ABI 1.1/);
    await expect(startSession(withAbiSection(screenModule(), 2, 0), openRecording(), gate.loader)).rejects.toBeInstanceOf(
      JbAbiError,
    );
    await expect(startSession(withAbiSection(screenModule(), 1, 2), openRecording(), gate.loader)).rejects.toBeInstanceOf(
      JbAbiError,
    );
    expect(gate.notes.read()).toEqual([]);
  });
});
