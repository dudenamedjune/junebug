export const HOST_IDS = ["ts", "c", "py", "swift", "kt"] as const;
export type HostId = (typeof HOST_IDS)[number];

export type InlinePart =
  | { readonly kind: "text"; readonly text: string }
  | { readonly kind: "code"; readonly text: string };

export type AdapterStatus = "verified" | "emitted";

export type Adapter = {
  readonly id: HostId;
  readonly command: string;
  readonly bindingFile: string;
  readonly status: AdapterStatus;
  readonly badge: string;
  readonly detail: readonly InlinePart[];
};

const text = (value: string): InlinePart => ({ kind: "text", text: value });
const code = (value: string): InlinePart => ({ kind: "code", text: value });

export const ADAPTERS: readonly Adapter[] = [
  {
    id: "ts",
    command: "jb build main.jb --target browser --emit-host ts",
    bindingFile: "junebug-host.d.ts",
    status: "verified",
    badge: "Verified in headless Chrome",
    detail: [text("hosts/web mounts the module with a capability bag.")],
  },
  {
    id: "c",
    command: "jb build main.jb --target native --emit-host c",
    bindingFile: "junebug-host.h",
    status: "verified",
    badge: "Verified on Linux",
    detail: [text("hosts/c/verify.sh prints "), code("c: ok")],
  },
  {
    id: "py",
    command: "jb build main.jb --target wasi --emit-host py",
    bindingFile: "junebug_host.py",
    status: "verified",
    badge: "Verified on Linux",
    detail: [
      text("hosts/python/verify.py prints "),
      code("python: ok"),
      text(". Also supports "),
      code("--target native"),
      text("."),
    ],
  },
  {
    id: "swift",
    command: "jb build main.jb --target native --emit-host swift",
    bindingFile: "JunebugHost.swift",
    status: "emitted",
    badge: "Emitted, ABI 2.0",
    detail: [text("Not yet run on macOS, Windows, iOS, or Android.")],
  },
  {
    id: "kt",
    command: "jb build main.jb --target native --emit-host kt",
    bindingFile: "JunebugHost.kt",
    status: "emitted",
    badge: "Emitted, ABI 2.0",
    detail: [
      text("Not yet run on macOS, Windows, iOS, or Android. Also supports "),
      code("--target wasi"),
      text("."),
    ],
  },
];

export const adapterById = (id: HostId): Adapter => {
  const found = ADAPTERS.find((adapter) => adapter.id === id);
  if (found === undefined) {
    return ADAPTERS[0] as Adapter;
  }
  return found;
};
