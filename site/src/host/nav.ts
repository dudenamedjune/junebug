import { type ActionId } from "./paint";

export const NAV: Readonly<Record<string, string>> = {
  workbench: "#workbench",
  purity: "#purity",
  why: "#why",
  adapters: "#adapters",
  main: "#main",
  github: "https://github.com/dudenamedjune/junebug",
};

export const NAV_HREFS: readonly string[] = Object.values(NAV);

export const navHref = (id: ActionId): string | null => {
  const href = NAV[id];
  if (href === undefined) {
    return null;
  }
  return href;
};
