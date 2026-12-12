import { action, comment, literal, name, plain, stem, type CodeLine } from "./marks";

export const DEMO_ORDER = ["counter", "words", "hello"] as const;
export type DemoModuleId = (typeof DEMO_ORDER)[number];

export type DemoModule = {
  readonly id: DemoModuleId;
  readonly file: string;
  readonly label: string;
  readonly prose: boolean;
  readonly lines: readonly CodeLine[];
};

const counterLines: readonly CodeLine[] = [
  [name("Counter"), plain(" "), stem("screen"), plain(".")],
  [stem("Start with"), plain(" "), name("count"), plain(" "), stem("at"), plain(" "), literal("0"), plain(".")],
  [stem("Show"), plain(" "), stem("the"), plain(" "), name("count"), plain(" "), stem("as the title"), plain(".")],
  [
    stem("Show"),
    plain(" "),
    stem("a"),
    plain(" "),
    literal('"+"'),
    plain(" "),
    stem("button"),
    plain(". "),
    action("When clicked"),
    plain(", "),
    action("add"),
    plain(" "),
    literal("1"),
    plain(" "),
    stem("to"),
    plain(" "),
    name("count"),
    plain("."),
  ],
  [
    stem("Show"),
    plain(" "),
    stem("a"),
    plain(" "),
    literal('"-"'),
    plain(" "),
    stem("button"),
    plain(". "),
    action("When clicked"),
    plain(", "),
    action("subtract"),
    plain(" "),
    literal("1"),
    plain(" "),
    stem("from"),
    plain(" "),
    name("count"),
    plain("."),
  ],
];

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

export const DEMO_MODULES: readonly DemoModule[] = [
  {
    id: "counter",
    file: "counter.jb",
    label: "Counter screen source, JCP-0010",
    prose: true,
    lines: counterLines,
  },
  {
    id: "words",
    file: "06-words/main.jb",
    label: "06-words source",
    prose: false,
    lines: wordsLines,
  },
  {
    id: "hello",
    file: "01-hello/main.jb",
    label: "01-hello source",
    prose: false,
    lines: helloLines,
  },
];

export const demoModule = (id: DemoModuleId): DemoModule => {
  const found = DEMO_MODULES.find((module) => module.id === id);
  if (found === undefined) {
    return DEMO_MODULES[0] as DemoModule;
  }
  return found;
};
