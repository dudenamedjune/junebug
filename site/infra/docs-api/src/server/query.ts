// The only text the user controls. Normalize it, bound it, and ship it as a JSON string literal.
export type QueryResult =
  | { readonly ok: true; readonly query: string }
  | { readonly ok: false; readonly reason: "empty" | "too-long" | "forbidden-characters" };

// C0/C1 controls, bidi overrides and isolates, zero-width characters.
const FORBIDDEN = /[\u0000-\u0008\u000B-\u001F\u007F-\u009F\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u2069\uFEFF]/u;

export const normalizeQuery = (raw: string, maxChars: number): QueryResult => {
  const text = raw.normalize("NFC").replace(/\s+/gu, " ").trim();
  return FORBIDDEN.test(text)
    ? { ok: false, reason: "forbidden-characters" }
    : text.length === 0
      ? { ok: false, reason: "empty" }
      : [...text].length > maxChars
        ? { ok: false, reason: "too-long" }
        : { ok: true, query: text };
};

// A query becomes data, never prompt structure: JSON escaping removes quotes, newlines and fake delimiters.
export const quoteQuery = (query: string): string => JSON.stringify(query);
