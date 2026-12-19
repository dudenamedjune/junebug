// Typed shape of the host ABI and plugin contract facts. scripts/extract-ground-truth.ts fills it from files; nothing here is hand-typed data.

export type VerifiedRun = {
  readonly runner: string;
  readonly result: string;
  // false for rows the freeze doc says were not run (Swift, Kotlin, macOS, Windows, iOS, Android).
  readonly executed: boolean;
};

export type HostAbiFacts = {
  readonly major: number;
  readonly minor: number;
  readonly accepts: readonly string[];
  readonly rejects: readonly string[];
  readonly imports: { readonly module: string; readonly required: readonly string[]; readonly optional: readonly string[] };
  readonly exports: { readonly every: readonly string[]; readonly stateModuleOnly: readonly string[] };
  readonly nonStoreModules: readonly string[];
  readonly eventBufCapBytes: number;
  readonly retainedStateCapBytesPerSide: number;
  readonly floatBufferBytes: number;
  readonly stateFormatByte: number;
  readonly eventEnvelope: { readonly versionByte: number; readonly lengthBytes: number; readonly endian: string; readonly copy: string };
  readonly traps: Readonly<Record<"preEntry" | "oversize" | "frame" | "retainedState", { readonly message: string; readonly haltCode: number }>>;
  readonly stateModule: { readonly hasMain: boolean; readonly init: string; readonly update: string };
  readonly languageVersion: string;
  readonly jcp0012Status: string;
  readonly soakMemoryBytes: number;
  readonly verifiedRuns: readonly VerifiedRun[];
  // Names that left the repo with JCP-0012. A claim that one is current is a stale claim.
  readonly retired: readonly string[];
};

export type PluginContractFacts = {
  readonly status: string;
  readonly draft: string;
  readonly onMain: boolean;
  readonly sha256: string;
  readonly hosts: readonly string[];
  readonly kinds: readonly string[];
  readonly liveCapabilities: readonly string[];
  readonly specifiedOnlyCapabilities: readonly string[];
  readonly errorCodes: readonly string[];
  readonly queueBoundPerOuterDispatch: number;
  readonly rejectedHooks: readonly string[];
  readonly taps: readonly string[];
};
