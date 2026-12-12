import { runJunebugDemo } from "./run";

export { runJunebugDemo };

export const JB_HOST_ABI_MAJOR = 1 as const;
export const JB_HOST_ABI_MINOR = 0 as const;

/** The nine host tokens a mount may override. Color, type, and shape stay on this side of the wasm boundary. */
export const JB_HOST_TOKENS = [
  "--jb-host-corner",
  "--jb-host-role-body",
  "--jb-host-role-title",
  "--jb-host-surface",
  "--jb-host-on-surface",
  "--jb-host-accent",
  "--jb-host-on-accent",
  "--jb-host-outline",
  "--jb-host-role-error-color",
] as const;

export type HostToken = (typeof JB_HOST_TOKENS)[number];
export type HostThemeName = "light" | "dark";
export type DemoId = "counter" | "words" | "hello";

export type JunebugHost = {
  readonly abiMajor: typeof JB_HOST_ABI_MAJOR;
  readonly abiMinor: typeof JB_HOST_ABI_MINOR;
  readonly theme: HostThemeName;
  readonly tokens: typeof JB_HOST_TOKENS;
};

export type WasmModuleMetric = {
  readonly id: DemoId;
  readonly file: string;
  readonly bytes: number | null;
};

export type WasmMetrics = {
  readonly abi: "1.0";
  readonly hostAbiMajor: typeof JB_HOST_ABI_MAJOR;
  readonly hostAbiMinor: typeof JB_HOST_ABI_MINOR;
  readonly modules: readonly WasmModuleMetric[];
};

export type DemoSuccess = {
  readonly kind: "success";
  readonly entry: number;
  readonly lines: readonly string[];
  readonly paints: readonly Uint8Array[];
};

export type DemoProblem = {
  readonly kind: "error" | "unavailable";
  readonly title: string;
  readonly detail: string;
  readonly hint: string;
};

export type DemoResult = DemoSuccess | DemoProblem;

export const jb_host_abi_check = (major: number, minor: number): void => {
  if (major !== JB_HOST_ABI_MAJOR || minor > JB_HOST_ABI_MINOR) {
    throw new Error(
      `junebug host ABI ${major}.${minor} is not supported by contract ${JB_HOST_ABI_MAJOR}.${JB_HOST_ABI_MINOR}`,
    );
  }
};

export const createJunebugHost = (theme: HostThemeName): JunebugHost => ({
  abiMajor: JB_HOST_ABI_MAJOR,
  abiMinor: JB_HOST_ABI_MINOR,
  theme,
  tokens: JB_HOST_TOKENS,
});

export const applyHostTheme = (root: HTMLElement, theme: HostThemeName): void => {
  root.setAttribute("data-jb-theme", theme);
};
