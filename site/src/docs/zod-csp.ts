const host = globalThis as typeof globalThis & {
  __zod_globalConfig?: { readonly jitless?: boolean };
};

host.__zod_globalConfig = {
  ...host.__zod_globalConfig,
  jitless: true,
};
