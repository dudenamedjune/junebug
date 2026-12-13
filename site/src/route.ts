import { useEffect, useState, type MouseEvent } from "react";

const currentPath = (): string => {
  if (typeof window === "undefined") {
    return "/";
  }
  return window.location.pathname;
};

export const isDocsPath = (pathname: string): boolean => pathname === "/docs" || pathname === "/docs/";

export const usePathname = (): string => {
  const [path, setPath] = useState(currentPath);
  useEffect(() => {
    const sync = (): void => {
      setPath(window.location.pathname);
    };
    window.addEventListener("popstate", sync);
    return () => window.removeEventListener("popstate", sync);
  }, []);
  return path;
};

export const go = (href: string): void => {
  window.history.pushState(null, "", href);
  window.dispatchEvent(new PopStateEvent("popstate"));
};

const modifiedClick = (event: MouseEvent<HTMLAnchorElement>): boolean =>
  event.metaKey || event.altKey || event.ctrlKey || event.shiftKey || event.button !== 0;

export const followAppLink = (event: MouseEvent<HTMLAnchorElement>): void => {
  if (event.defaultPrevented || modifiedClick(event)) {
    return;
  }
  const href = event.currentTarget.getAttribute("href");
  if (href === null || !href.startsWith("/")) {
    return;
  }
  event.preventDefault();
  const theme = new URLSearchParams(window.location.search).get("theme");
  if (theme === null || href.includes("theme=")) {
    go(href);
    return;
  }
  const joiner = href.includes("?") ? "&" : "?";
  go(`${href}${joiner}theme=${encodeURIComponent(theme)}`);
};
