import { JB_HOST_ABI_MAJOR, JB_HOST_ABI_MINOR, type DemoId, type WasmMetrics, type WasmModuleMetric } from "./types";

export const DEMO_IDS = ["counter", "words", "hello"] as const;

const EMPTY_METRICS: WasmMetrics = {
  abi: "1.0",
  hostAbiMajor: JB_HOST_ABI_MAJOR,
  hostAbiMinor: JB_HOST_ABI_MINOR,
  modules: DEMO_IDS.map((id) => ({ id, file: `${id}.wasm`, bytes: null })),
};

const isDemoId = (value: string): value is DemoId => DEMO_IDS.some((id) => id === value);

const metricFrom = (value: unknown): WasmModuleMetric | null => {
  if (typeof value !== "object" || value === null) {
    return null;
  }
  const record = value as { readonly id?: unknown; readonly file?: unknown; readonly bytes?: unknown };
  if (typeof record.id !== "string" || !isDemoId(record.id) || typeof record.file !== "string") {
    return null;
  }
  const bytes = typeof record.bytes === "number" ? record.bytes : null;
  return { id: record.id, file: record.file, bytes };
};

export const parseWasmMetrics = (value: unknown): WasmMetrics => {
  if (typeof value !== "object" || value === null) {
    return EMPTY_METRICS;
  }
  const record = value as { readonly modules?: unknown };
  if (!Array.isArray(record.modules)) {
    return EMPTY_METRICS;
  }
  const modules = record.modules.flatMap((item) => {
    const metric = metricFrom(item);
    if (metric === null) {
      return [];
    }
    return [metric];
  });
  return {
    abi: "1.0",
    hostAbiMajor: JB_HOST_ABI_MAJOR,
    hostAbiMinor: JB_HOST_ABI_MINOR,
    modules,
  };
};

export type DemoAsset = { readonly id: DemoId; readonly bytes: Uint8Array | null };

const WASM_MAGIC = [0x00, 0x61, 0x73, 0x6d] as const;

const hasWasmMagic = (bytes: Uint8Array): boolean =>
  WASM_MAGIC.every((byte, index) => bytes[index] === byte);

/** A 200 HTML fallback is not a module. Missing files stay unavailable. */
export const wasmBytesOrNull = (ok: boolean, contentType: string, bytes: Uint8Array): Uint8Array | null => {
  if (!ok || contentType.includes("text/html") || !hasWasmMagic(bytes)) {
    return null;
  }
  return bytes;
};

const readBytes = async (response: Response): Promise<Uint8Array | null> => {
  const bytes = new Uint8Array(await response.arrayBuffer());
  return wasmBytesOrNull(response.ok, response.headers.get("content-type") ?? "", bytes);
};

export const loadDemoAssets = async (): Promise<{ readonly metrics: WasmMetrics; readonly modules: readonly DemoAsset[] }> => {
  const [metricsResponse, ...moduleResponses] = await Promise.all([
    fetch("/wasm/wasm-metrics.json"),
    ...DEMO_IDS.map((id) => fetch(`/wasm/${id}.wasm`)),
  ]);
  const metrics = metricsResponse?.ok ? parseWasmMetrics(await metricsResponse.json()) : EMPTY_METRICS;
  const modules = await Promise.all(
    DEMO_IDS.map(async (id, index) => ({
      id,
      bytes: await readBytes(moduleResponses[index] ?? new Response(null, { status: 404 })),
    })),
  );
  return { metrics, modules };
};
