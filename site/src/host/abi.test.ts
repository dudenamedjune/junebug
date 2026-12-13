import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { readModuleAbi, withAbiSection } from "./abi";
import { JbAbiError, jb_host_abi_check } from "./junebug-host";
import { abiShapeModule, stateModule } from "./state-fixture";

const hello = (): Uint8Array =>
  Uint8Array.from(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../wasm/01-hello.wasm")));

describe("readModuleAbi", () => {
  it("reads ABI 2.0 from an untagged module and from the last custom section", () => {
    expect(readModuleAbi(hello())).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(abiShapeModule(["jb_event_buf_ptr"]))).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(abiShapeModule([]))).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(stateModule())).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(withAbiSection(hello(), 2, 0))).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(withAbiSection(withAbiSection(hello(), 1, 0), 2, 0))).toEqual({ major: 2, minor: 0 });
  });

  it("reports stamped 1.0, 1.1, 2.1, and 3.0 without treating event exports as minor 1", () => {
    expect(readModuleAbi(withAbiSection(hello(), 1, 0))).toEqual({ major: 1, minor: 0 });
    expect(readModuleAbi(withAbiSection(stateModule(), 1, 1))).toEqual({ major: 1, minor: 1 });
    expect(readModuleAbi(withAbiSection(abiShapeModule(["jb_event_buf_cap"]), 2, 1))).toEqual({ major: 2, minor: 1 });
    expect(readModuleAbi(withAbiSection(hello(), 3, 0))).toEqual({ major: 3, minor: 0 });
    expect(() => jb_host_abi_check(2, 0)).not.toThrow();
    expect(() => jb_host_abi_check(1, 0)).toThrow(JbAbiError);
    expect(() => jb_host_abi_check(1, 1)).toThrow(JbAbiError);
    expect(() => jb_host_abi_check(2, 1)).toThrow(JbAbiError);
    expect(() => jb_host_abi_check(3, 0)).toThrow(JbAbiError);
  });
});
