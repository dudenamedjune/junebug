import helloUrl from "./01-hello.wasm?url";
import wordsUrl from "./06-words.wasm?url";
import counterUrl from "./05-counter.wasm?url";
import pqUrl from "./pq-browser.wasm?url";
import type { DemoModuleId } from "../data/modules";

export const DEMO_WASM_URL: Readonly<Record<DemoModuleId, string>> = {
  "01-hello": helloUrl,
  "06-words": wordsUrl,
  "05-counter": counterUrl,
  "pq-browser": pqUrl,
};
