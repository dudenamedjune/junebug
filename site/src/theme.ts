import { useEffect, useState } from "react";
import { applyHostTheme, type HostThemeName } from "./host/types";

const THEME_KEY = "jb-theme-b";
const NEXT_THEME: Readonly<Record<HostThemeName, HostThemeName>> = {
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

export const readTheme = (): HostThemeName => {
  const requested = searchValue("theme") ?? storedTheme() ?? document.documentElement.getAttribute("data-jb-theme");
  if (requested === "dark") {
    return "dark";
  }
  return "light";
};

const rememberTheme = (theme: HostThemeName): void => {
  try {
    window.localStorage.setItem(THEME_KEY, theme);
  } catch {
    return;
  }
};

export const useTheme = (): { readonly theme: HostThemeName; readonly toggleTheme: () => void } => {
  const [theme, setTheme] = useState<HostThemeName>(readTheme);
  useEffect(() => {
    applyHostTheme(document.documentElement, theme);
  }, [theme]);
  const toggleTheme = () => {
    const next = NEXT_THEME[theme];
    rememberTheme(next);
    setTheme(next);
  };
  return { theme, toggleTheme };
};
