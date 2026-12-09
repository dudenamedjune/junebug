// parse "key = value" lines; every failure is a value, never an exception
type ConfigError =
  | { kind: "badLine"; line: number; content: string }
  | { kind: "badNumber"; line: number; content: string };

type Entry = { key: string; value: number };
type Result<T, E> = { ok: true; value: T } | { ok: false; error: E };

function describe(error: ConfigError): string {
  switch (error.kind) {
    case "badLine":
      return `line ${error.line}: expected key = value, got "${error.content}"`;
    case "badNumber":
      return `line ${error.line}: not a number: "${error.content}"`;
  }
}

function isContent(line: string): boolean {
  return line.trim() !== "" && !line.trim().startsWith("#");
}

function parseLine(number: number, content: string): Result<Entry, ConfigError> {
  const parts = content.split("=");
  if (parts.length !== 2) return { ok: false, error: { kind: "badLine", line: number, content } };
  const raw = parts[1].trim();
  if (!/^-?\d+$/.test(raw)) return { ok: false, error: { kind: "badNumber", line: number, content: raw } };
  return { ok: true, value: { key: parts[0].trim(), value: Number(raw) } };
}

function parseConfig(source: string): Result<Entry[], ConfigError> {
  const entries: Entry[] = [];
  const rows = source.split("\n").map((value, index) => ({ index, value }));
  for (const row of rows.filter((row) => isContent(row.value))) {
    const result = parseLine(row.index + 1, row.value.trim());
    if (!result.ok) return result;
    entries.push(result.value);
  }
  return { ok: true, value: entries };
}

const good = "# limits\nwidth = 80\nheight = 24";
const bad = "width = 80\ndepth = deep";
for (const source of [good, bad]) {
  const result = parseConfig(source);
  if (result.ok) console.log(result.value.map((entry) => `${entry.key} -> ${entry.value}`).join(", "));
  else console.log(`error: ${describe(result.error)}`);
}
