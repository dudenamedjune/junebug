/** Line map from a lowered file back to a .jb source. Source map version 3, one segment per marked line. */

const CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

export type JbMap = {
  version: 3;
  file: string;
  sources: string[];
  mappings: string;
};

export function encodeVlq(value: number): string {
  let vlq = value < 0 ? (-value << 1) | 1 : value << 1;
  let out = "";
  while (true) {
    let digit = vlq & 31;
    vlq >>>= 5;
    if (vlq > 0) digit |= 32;
    out += CHARS[digit];
    if (vlq <= 0) return out;
  }
}

export function decodeVlq(text: string, at: { i: number }): number {
  let shift = 0;
  let result = 0;
  while (at.i < text.length) {
    const digit = CHARS.indexOf(text[at.i]);
    at.i += 1;
    if (digit < 0) throw new Error("bad vlq");
    result += (digit & 31) << shift;
    if ((digit & 32) === 0) break;
    shift += 5;
  }
  const negative = (result & 1) === 1;
  const magnitude = result >> 1;
  return negative ? -magnitude : magnitude;
}

export function buildMap(file: string, source: string, marks: { generatedLine: number; sourceLine: number }[]): JbMap {
  const lines: string[] = [];
  let lastGen = 0;
  let lastSrc = 0;
  const sorted = [...marks].sort((a, b) => a.generatedLine - b.generatedLine);
  for (const mark of sorted) {
    while (lines.length < mark.generatedLine - 1) lines.push("");
    const segment = encodeVlq(0) + encodeVlq(0) + encodeVlq(mark.sourceLine - 1 - lastSrc) + encodeVlq(0);
    lines.push(segment);
    lastGen = mark.generatedLine;
    lastSrc = mark.sourceLine - 1;
    void lastGen;
  }
  return { version: 3, file, sources: [source], mappings: lines.join(";") };
}

export function resolve(map: JbMap, generatedLine: number): { source: string; line: number } | null {
  const rows = map.mappings.split(";");
  const row = rows[generatedLine - 1];
  if (!row) return null;
  const at = { i: 0 };
  decodeVlq(row, at);
  const sourceIndex = decodeVlq(row, at);
  const sourceLine = decodeVlq(row, at);
  return { source: map.sources[sourceIndex], line: sourceLine + 1 };
}

export function marksFromComments(text: string): { generatedLine: number; source: string; sourceLine: number }[] {
  return text.split("\n").flatMap((line, index) => {
    const match = line.match(/jb:(\S+):(\d+)/);
    if (!match) return [];
    return [{ generatedLine: index + 1, source: match[1], sourceLine: Number(match[2]) }];
  });
}
