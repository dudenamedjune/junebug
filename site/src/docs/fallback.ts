import { FALLBACK_ENTRIES, type FallbackEntry } from "./facts";

const wordsOf = (text: string): readonly string[] => {
  const found = text
    .toLowerCase()
    .split(/[^a-z0-9]+/u)
    .filter((word) => word.length > 0);
  return found.filter((word, index) => found.indexOf(word) === index);
};

export const overlapScore = (query: string, entry: FallbackEntry): number => {
  const wanted = new Set(wordsOf(query));
  return wordsOf(`${entry.prompt} ${entry.id}`).filter((word) => wanted.has(word)).length;
};

type Best = { readonly score: number; readonly entry: FallbackEntry };

export const bestEntry = (query: string, entries: readonly FallbackEntry[] = FALLBACK_ENTRIES): FallbackEntry | null => {
  const best = entries.reduce<Best | null>((current, entry) => {
    const score = overlapScore(query, entry);
    if (score === 0) {
      return current;
    }
    if (current === null || score > current.score) {
      return { score, entry };
    }
    return current;
  }, null);
  return best === null ? null : best.entry;
};
