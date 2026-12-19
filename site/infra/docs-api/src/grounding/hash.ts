// FNV-1a over UTF-16 code units. Shared by the extractor and the validator.
export const fnv1a = (text: string): number =>
  [...text].reduce(
    (hash, char) => Math.imul(hash ^ (char.codePointAt(0) ?? 0), 0x01000193) >>> 0,
    0x811c9dc5,
  );

const COMMENT_PREFIX = /^\s*(?:\/\/+|\/\*+|\*+\/?|--|#+|>)\s?/;

export const normalizeQuote = (text: string): string => text.replace(/\s+/g, " ").trim();

// Units a quote may equal: each stripped line, and each sentence inside it.
export const quotableUnits = (fileText: string): readonly string[] =>
  fileText
    .split("\n")
    .map((line) => normalizeQuote(line.replace(COMMENT_PREFIX, "")))
    .filter((line) => line.length > 0)
    .flatMap((line) => [line, ...line.split(/(?<=[.!?])\s+/).map(normalizeQuote)])
    .filter((unit) => unit.length > 0);
