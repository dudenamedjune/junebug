import { isKnownIntent } from "./facts";

const FORBIDDEN = /[\u0000-\u0008\u000B-\u001F\u007F-\u009F\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u2069\uFEFF]/u;
const MAX_CODE_POINTS = 200;

export type DocsRequest =
  | { readonly kind: "intent"; readonly id: string }
  | { readonly kind: "query"; readonly text: string }
  | { readonly kind: "none" };

export const normalizeQuery = (text: string): string | null => {
  const normalized = text.normalize("NFC");
  if (FORBIDDEN.test(normalized)) {
    return null;
  }
  const collapsed = normalized.replace(/\s+/gu, " ").trim();
  if (collapsed.length === 0 || [...collapsed].length > MAX_CODE_POINTS) {
    return null;
  }
  return collapsed;
};

const themeParam = (params: URLSearchParams): string | null => {
  if (!params.has("theme")) {
    return null;
  }
  return params.get("theme") ?? "";
};

export const readTheme = (search: string): string | null => themeParam(new URLSearchParams(search));

export const readRequest = (search: string): DocsRequest => {
  const params = new URLSearchParams(search);
  const intent = params.get("intent");
  if (intent !== null && isKnownIntent(intent)) {
    return { kind: "intent", id: intent };
  }
  const raw = params.get("q");
  if (raw === null) {
    return { kind: "none" };
  }
  const text = normalizeQuery(raw);
  if (text === null) {
    return { kind: "none" };
  }
  return { kind: "query", text };
};

const encode = (value: string): string => encodeURIComponent(value);

const ownParam = (request: DocsRequest): string => {
  if (request.kind === "intent") {
    return `intent=${encode(request.id)}`;
  }
  if (request.kind === "query") {
    return `q=${encode(request.text)}`;
  }
  return "";
};

export const canonicalSearch = (request: DocsRequest, theme: string | null): string => {
  const themePart = theme === null ? "" : `theme=${encode(theme)}`;
  const parts = [ownParam(request), themePart].filter((part) => part.length > 0);
  if (parts.length === 0) {
    return "";
  }
  return `?${parts.join("&")}`;
};

export const canonicalHref = (search: string): string => {
  const request = readRequest(search);
  return `/docs${canonicalSearch(request, readTheme(search))}`;
};

export const requestKey = (request: DocsRequest): string => {
  if (request.kind === "intent") {
    return `intent:${request.id}`;
  }
  if (request.kind === "query") {
    return `query:${request.text}`;
  }
  return "none";
};
