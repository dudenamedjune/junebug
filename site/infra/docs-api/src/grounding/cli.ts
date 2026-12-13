import { CLI_COMMANDS, CLI_GLOBAL_FLAGS, REPO_PATHS, type CommandSpec } from "./registry";

type Scan = {
  readonly pendingFlag: string | null;
  readonly flags: readonly string[];
  readonly positionals: readonly string[];
  readonly problems: readonly string[];
};

const EMPTY: Scan = { pendingFlag: null, flags: [], positionals: [], problems: [] };

const takeValue = (spec: CommandSpec, scan: Scan, flag: string, token: string): Scan => {
  const value = spec.flags[flag];
  const allowed = value?.kind !== "one-of" || value.values.includes(token);
  const problem = allowed ? [] : [`${flag} ${token} is not one of the values in tools/cli/src/main.rs`];
  return { ...scan, pendingFlag: null, problems: [...scan.problems, ...problem] };
};

const takeFlag = (spec: CommandSpec, scan: Scan, token: string): Scan => {
  const value = spec.flags[token];
  if (value === undefined) {
    return { ...scan, problems: [...scan.problems, `unknown flag ${token}`] };
  }
  const repeated = scan.flags.includes(token) ? [`${token} was given twice`] : [];
  return {
    ...scan,
    pendingFlag: value.kind === "switch" ? null : token,
    flags: [...scan.flags, token],
    problems: [...scan.problems, ...repeated],
  };
};

const step = (spec: CommandSpec) => (scan: Scan, token: string): Scan => {
  if (scan.pendingFlag !== null) {
    return takeValue(spec, scan, scan.pendingFlag, token);
  }
  if (token.startsWith("-")) {
    return takeFlag(spec, scan, token);
  }
  return { ...scan, positionals: [...scan.positionals, token] };
};

const positionalProblems = (spec: CommandSpec, positionals: readonly string[]): readonly string[] => {
  const tooMany = positionals.length > spec.positionals ? [`takes at most ${spec.positionals} path`] : [];
  const missing = spec.positionals > 0 && !spec.passthrough && positionals.length === 0 ? ["needs a path"] : [];
  const unknownPaths = spec.passthrough
    ? []
    : positionals.filter((path) => path.endsWith(".jb") && !REPO_PATHS.has(path)).map((path) => `${path} is not in the repo`);
  return [...tooMany, ...missing, ...unknownPaths];
};

const checkCommand = (name: string, spec: CommandSpec, args: readonly string[]): readonly string[] => {
  if (spec.passthrough) {
    return [];
  }
  const scan = args.reduce(step(spec), EMPTY);
  const dangling = scan.pendingFlag === null ? [] : [`${scan.pendingFlag} needs a value`];
  const asksHelp = scan.flags.includes("-h") || scan.flags.includes("--help");
  const missing = asksHelp ? [] : spec.required.filter((flag) => !scan.flags.includes(flag)).map((flag) => `jb ${name} needs ${flag}`);
  const positional = asksHelp ? [] : positionalProblems(spec, scan.positionals);
  return [...scan.problems, ...dangling, ...missing, ...positional];
};

// Returns the problems with one `jb ...` command line. An empty list means main.rs accepts it.
export const cliProblems = (command: string): readonly string[] => {
  const [head, sub, ...args] = command.trim().split(/\s+/);
  if (head !== "jb") {
    return [`${command} does not start with jb`];
  }
  if (sub === undefined) {
    return ["jb needs a command"];
  }
  if (CLI_GLOBAL_FLAGS.includes(sub)) {
    return args.length === 0 ? [] : [`jb ${sub} takes no arguments`];
  }
  const spec = CLI_COMMANDS[sub];
  if (spec === undefined) {
    return [`unknown command ${sub}`];
  }
  return checkCommand(sub, spec, args).map((problem) => `${command}: ${problem}`);
};

const KNOWN_FLAGS: ReadonlySet<string> = new Set([
  ...CLI_GLOBAL_FLAGS,
  ...Object.values(CLI_COMMANDS).flatMap((spec) => Object.keys(spec.flags)),
]);

// Commands and lone flags a writer put in backticks.
export const backtickCommands = (text: string): readonly string[] =>
  [...text.matchAll(/`([^`]+)`/g)].map((match) => match[1] ?? "").filter((span) => /^jb\s/.test(span));

export const backtickFlagProblems = (text: string): readonly string[] =>
  [...text.matchAll(/`(--?[a-zA-Z][\w-]*)(?:\s[^`]*)?`/g)]
    .map((match) => match[1] ?? "")
    .filter((flag) => !KNOWN_FLAGS.has(flag))
    .map((flag) => `unknown flag ${flag}`);
