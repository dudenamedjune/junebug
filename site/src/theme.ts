import { useEffect, useState } from "react";

export type JbTheme = "light" | "dark";

const THEME_KEY = "jb-theme-b";
const NEXT_THEME: Readonly<Record<JbTheme, JbTheme>> = {
  light: "dark",
  dark: "light",
};

const searchValue = (name: string): string | null => {
  if (typeof window === "undefined") {
    return null;
  }
  return new URLSearchParams(window.location.search).get(name);
};

const storedTheme = (): string | null => {
  try {
    return window.localStorage.getItem(THEME_KEY);
  } catch {
    return null;
  }
};

const applyHostTheme = (root: HTMLElement, theme: JbTheme): void => {
  root.setAttribute("data-jb-theme", theme);
};

const documentTheme = (): string | null => {
  if (typeof document === "undefined") {
    return null;
  }
  return document.documentElement.getAttribute("data-jb-theme");
};

export const readTheme = (): JbTheme => {
  const requested = searchValue("theme") ?? storedTheme() ?? documentTheme();
  if (requested === "dark") {
    return "dark";
  }
  return "light";
};

const rememberTheme = (theme: JbTheme): void => {
  try {
    window.localStorage.setItem(THEME_KEY, theme);
  } catch {
    return;
  }
};

export const useTheme = (): { readonly theme: JbTheme; readonly toggleTheme: () => void } => {
  const [theme, setTheme] = useState<JbTheme>("light");
  useEffect(() => {
    const next = readTheme();
    applyHostTheme(document.documentElement, next);
    setTheme(next);
  }, []);
  const toggleTheme = () => {
    const next = NEXT_THEME[theme];
    rememberTheme(next);
    applyHostTheme(document.documentElement, next);
    setTheme(next);
  };
  return { theme, toggleTheme };
};
