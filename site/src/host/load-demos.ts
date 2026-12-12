import metrics from "../generated/wasm-metrics.json";
import { openRecording, runModule, type JbAbi } from "./junebug-host";

const abi: JbAbi = metrics.abi;

export type DemoRun = {
  readonly id: string;
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
  readonly paints: number;
  readonly randomFills: number;
};

const failedRun = (id: string, stderr: string): DemoRun => ({
  id,
  status: 1,
  stdout: "",
  stderr,
  paints: 0,
  randomFills: 0,
});

const loadOne = async (demo: (typeof metrics.demos)[number], signal: AbortSignal): Promise<DemoRun> => {
  const response = await fetch(`/${demo.wasmPath}`, { signal });
  if (!response.ok) {
    return failedRun(demo.id, `missing ${demo.wasmPath}\n`);
  }
  const bytes = new Uint8Array(await response.arrayBuffer());
  if (signal.aborted) {
    return failedRun(demo.id, "aborted\n");
  }
  const recording = openRecording();
  const outcome = runModule(bytes, recording, abi);
  const transcript = recording.transcript();
  return {
    id: demo.id,
    status: outcome.status,
    stdout: transcript.stdout,
    stderr: transcript.stderr,
    paints: transcript.paints,
    randomFills: transcript.randomFills,
  };
};

export const loadDemoRuns = (signal: AbortSignal): Promise<readonly DemoRun[]> =>
  Promise.all(metrics.demos.map((demo) => loadOne(demo, signal)));
