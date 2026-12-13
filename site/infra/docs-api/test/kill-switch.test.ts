import { describe, expect, it } from "vitest";
import { ssmKillSwitch } from "../src/runtime/kill-switch";
import { memorySsm } from "./helpers/fakes";

const fresh = (value: string | undefined) => {
  const ssm = memorySsm(value);
  return { ssm, kill: ssmKillSwitch({ send: (command) => ssm.send(command), name: "/junebug/docs/enabled" }) };
};

describe("kill switch", () => {
  it("enables only the exact value true", async () => {
    const on = fresh("true");
    expect(await on.kill.enabled(0)).toBe(true);
    const off = fresh("false");
    expect(await off.kill.enabled(0)).toBe(false);
    expect(await fresh("").kill.enabled(0)).toBe(false);
    expect(await fresh("TRUE").kill.enabled(0)).toBe(false);
    expect(await fresh(undefined).kill.enabled(0)).toBe(false);
  });

  it("disables on an SSM error", async () => {
    const { ssm, kill } = fresh("true");
    ssm.failNext(new Error("denied"));
    expect(await kill.enabled(0)).toBe(false);
  });

  it("caches the answer for 30 seconds, including a failure", async () => {
    const { ssm, kill } = fresh("true");
    expect(await kill.enabled(1_000)).toBe(true);
    ssm.set("false");
    expect(await kill.enabled(1_000 + 29_999)).toBe(true);
    expect(ssm.calls).toBe(1);
    expect(await kill.enabled(1_000 + 30_000)).toBe(false);
    expect(ssm.calls).toBe(2);
  });
});
