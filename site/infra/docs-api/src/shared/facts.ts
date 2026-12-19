// The only ground truth the browser carries: a commit, the ABI numbers, four expected outputs, four verified host rows.
// Everything else (CLI grammar, diagnostic codes, quotable sentence hashes) stays on the server.
import facts from "./generated/client-facts.json";
import type { DemoId, HostLang } from "../catalog/spec";

export const GROUND_TRUTH_COMMIT: string = facts.commit;

// tools/codegen/src/host.rs, rt_more.c JB_EVENT_MAX and JB_STATE_CAP.
export const HOST_ABI_SUMMARY: Readonly<{ major: number; minor: number; eventBufCapBytes: number; retainedStateCapBytesPerSide: number }> = facts.abi;

// examples/*/expected.txt, and site/demos/pq-browser.jb prints "pq ok".
export const DEMO_EXPECTED: Readonly<Record<DemoId, string>> = facts.demoExpected;

// Real runners at ad042948 (docs/abi/v1-freeze.md "Verified platforms"): hosts/web/verify.mjs (headless Chromium), hosts/web/screen-proof.mjs (Playwright Chromium and WebKit), hosts/c/verify.sh and hosts/python/verify.py (Linux native).
export const VERIFIED_HOSTS: readonly { readonly lang: HostLang; readonly platform: string; readonly proof: string }[] = [
  { lang: "ts", platform: "headless Chromium", proof: "hosts/web/verify.mjs" },
  { lang: "ts", platform: "headless WebKit", proof: "hosts/web/screen-proof.mjs" },
  { lang: "c", platform: "Linux native", proof: "hosts/c/verify.sh" },
  { lang: "py", platform: "Linux native", proof: "hosts/python/verify.py" },
];
