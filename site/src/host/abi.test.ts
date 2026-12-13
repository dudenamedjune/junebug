import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { readModuleAbi, withAbiSection } from "./abi";
import { JbAbiError, jb_host_abi_check } from "./junebug-host";
import { abiShapeModule, screenModule } from "./screen-fixture";

const hello = (): Uint8Array =>
  Uint8Array.from(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../wasm/01-hello.wasm")));

describe("readModuleAbi", () => {
  it("keeps the shipped demos at 1.0", () => {
    expect(readModuleAbi(hello())).toEqual({ major: 1, minor: 0 });
    expect(readModuleAbi(withAbiSection(hello(), 1, 0))).toEqual({ major: 1, minor: 0 });
  });

  it("infers 1.1 from either event buffer export", () => {
    expect(readModuleAbi(abiShapeModule(["jb_event_buf_ptr"]))).toEqual({ major: 1, minor: 1 });
    expect(readModuleAbi(abiShapeModule(["jb_event_buf_cap"]))).toEqual({ major: 1, minor: 1 });
    expect(readModuleAbi(abiShapeModule([]))).toEqual({ major: 1, minor: 0 });
    expect(readModuleAbi(screenModule())).toEqual({ major: 1, minor: 1 });
    expect(readModuleAbi(withAbiSection(screenModule(), 1, 0))).toEqual({ major: 1, minor: 1 });
  });

  it("rejects major 2 and a minor above the host", () => {
    expect(readModuleAbi(withAbiSection(hello(), 2, 0))).toEqual({ major: 2, minor: 0 });
    expect(readModuleAbi(withAbiSection(abiShapeModule([]), 1, 2))).toEqual({ major: 1, minor: 2 });
    expect(() => jb_host_abi_check(2, 0)).toThrow(JbAbiError);
    expect(() => jb_host_abi_check(1, 2)).toThrow(JbAbiError);
    expect(() => jb_host_abi_check(1, 1)).not.toThrow();
  });
});
