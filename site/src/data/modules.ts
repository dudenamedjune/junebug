import counterSource from "../../../examples/05-counter/main.jb?raw";
import pqSource from "../../demos/pq-browser.jb?raw";
import { comment, literal, name, plain, stem, type CodeLine } from "./marks";

export const DEMO_ORDER = ["01-hello", "06-words", "05-counter", "pq-browser"] as const;
export type DemoModuleId = (typeof DEMO_ORDER)[number];

export type DemoModule = {
  readonly id: DemoModuleId;
  readonly file: string;
  readonly label: string;
  readonly prose: boolean;
  readonly lines: readonly CodeLine[];
};

const wordsLines: readonly CodeLine[] = [
  [comment("-- count the words. the table is built by the pipeline, not by a changing total.")],
  [
    stem("Remember"),
    plain(" the "),
    name("source"),
    plain(" "),
    stem("as"),
    plain(" "),
    literal('"the cat and the hat and the bat"'),
    plain("."),
  ],
  [stem("From"), plain(" the words of the "), name("source"), plain(":")],
  [plain("  "), stem("Count each"), plain(" "), name("word"), plain(" "), stem("into a table called"), plain(" "), name("counts"), plain(".")],
  [stem("From"), plain(" the entries of the "), name("counts"), plain(":")],
  [
    plain("  "),
    stem("Keep each"),
    plain(" "),
    name("entry"),
    plain(" "),
    stem("where"),
    plain(" the "),
    name("value"),
    plain(" "),
    stem("is more than"),
    plain(" "),
    literal("1"),
    plain("."),
  ],
  [plain("  "), stem("Order by"), plain(" the "), name("value"), plain(", "), stem("highest first"), plain(".")],
  [
    plain("  "),
    stem("Write each"),
    plain(" "),
    name("entry"),
    plain(" "),
    stem("as"),
    plain(" the "),
    name("key"),
    plain(", "),
    stem("followed by"),
    plain(" "),
    literal('" x"'),
    plain(", "),
    stem("followed by"),
    plain(" the "),
    name("value"),
    plain("."),
  ],
  [plain("  "), stem("Call the result"), plain(" "), name("repeated"), plain(".")],
  [
    stem("Say"),
    plain(" the count of the "),
    name("counts"),
    plain(", "),
    stem("followed by"),
    plain(" "),
    literal('" distinct words"'),
    plain("."),
  ],
  [stem("Say"), plain(" the "), name("repeated"), plain(" "), stem("joined with"), plain(" "), literal('", "'), plain(".")],
];

const helloLines: readonly CodeLine[] = [
  [comment("-- the smallest program")],
  [stem("Say"), plain(" "), literal('"hello, world"'), plain(".")],
];

const sourceLines = (source: string): readonly CodeLine[] =>
  source.replace(/\n$/, "").split("\n").map((text) => (text.startsWith("--") ? [comment(text)] : [plain(text)]));

export const DEMO_MODULES: readonly DemoModule[] = [
  {
    id: "01-hello",
    file: "01-hello/main.jb",
    label: "01-hello source",
    prose: false,
    lines: helloLines,
  },
  {
    id: "06-words",
    file: "06-words/main.jb",
    label: "06-words source",
    prose: false,
    lines: wordsLines,
  },
  {
    id: "05-counter",
    file: "05-counter/main.jb",
    label: "05-counter source",
    prose: true,
    lines: sourceLines(counterSource),
  },
  {
    id: "pq-browser",
    file: "pq-browser.jb",
    label: "pq-browser source. ML-DSA-65 sign and verify, then XChaCha20-Poly1305 seal and open. Ephemeral keys. cryptoProve only.",
    prose: false,
    lines: sourceLines(pqSource),
  },
];

export const lineText = (line: CodeLine): string => line.map((piece) => piece.text).join("");

export const sourceText = (module: DemoModule): string => `${module.lines.map(lineText).join("\n")}\n`;

export const demoModule = (id: DemoModuleId): DemoModule => {
  const found = DEMO_MODULES.find((module) => module.id === id);
  if (found === undefined) {
    return DEMO_MODULES[0] as DemoModule;
  }
  return found;
};
