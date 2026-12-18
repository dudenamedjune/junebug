import type { Draft, Widget } from "../catalog/spec";
import { backtickCommands, backtickFlagProblems, cliProblems } from "./cli";
import { fnv1a, normalizeQuote } from "./hash";
import {
  DEMO_EXPECTED,
  DEMO_SOURCES,
  DIAGNOSTIC_CODES,
  EXPLAINERS,
  HEADINGS,
  HOST_ABI,
  REPO_PATHS,
  SENTENCE_HASHES,
  SPEC_SECTIONS,
  UNSHIPPED,
  UNVERIFIED_PLATFORMS,
  VERIFIED_HOSTS,
} from "./registry";
import { parseShape } from "./shape";
import type { Rejection, RejectionCode } from "./types";

export type { Rejection, RejectionCode } from "./types";

export type Verdict = { readonly ok: true; readonly widget: Widget } | { readonly ok: false; readonly rejections: readonly Rejection[] };

// A guarded text may name an unshipped feature or an unverified platform, because it says so as a caveat.
type Text = { readonly path: string; readonly text: string; readonly guarded: boolean };

const TEXTS: { readonly [K in Widget["kind"]]: (widget: Extract<Widget, { kind: K }>) => readonly Text[] } = {
  Callout: (w) => {
    const guarded = w.tone !== "info";
    return [
      { path: "title", text: w.title, guarded },
      { path: "body", text: w.body, guarded },
      ...w.cites.map((cite, i) => ({ path: `cites/${i}`, text: cite, guarded })),
    ];
  },
  SpecReference: (w) => [
    { path: "file", text: w.file, guarded: false },
    { path: "section", text: w.section, guarded: false },
    { path: "quote", text: w.quote, guarded: true },
  ],
  WasmDemo: (w) => [
    { path: "command", text: w.command, guarded: false },
    { path: "expect", text: w.expect, guarded: false },
  ],
  CapabilityBagInspector: () => [],
  DiagnosticExplainer: (w) => [
    { path: "code", text: w.code, guarded: false },
    { path: "summary", text: w.summary, guarded: false },
    { path: "bad", text: w.bad, guarded: true },
    { path: "fixed", text: w.fixed, guarded: true },
    { path: "source", text: w.source, guarded: false },
  ],
  AdapterRecipeDiff: (w) =>
    w.rows.flatMap((row, i) => [
      { path: `rows/${i}/platform`, text: row.platform, guarded: row.status === "emitted-only" },
      { path: `rows/${i}/command`, text: row.command, guarded: false },
    ]),
};

const textsOf = (widget: Widget): readonly Text[] =>
  (TEXTS[widget.kind] as (w: Widget) => readonly Text[])(widget);

export const widgetTexts = (widget: Widget): readonly string[] => textsOf(widget).map((field) => field.text);

const commandsOf = (widget: Widget): readonly string[] => {
  const fromProse = textsOf(widget).flatMap((t) => backtickCommands(t.text));
  const structured =
    widget.kind === "WasmDemo" ? [widget.command] : widget.kind === "AdapterRecipeDiff" ? widget.rows.map((row) => row.command) : [];
  return [...structured, ...fromProse];
};

type Rule = (widget: Widget) => readonly Rejection[];

const rejection = (widget: Widget, code: RejectionCode) => (detail: string): Rejection => ({ code, widgetId: widget.id, detail });

type MarkupPattern = { readonly name: string; readonly pattern: RegExp };

// Grounded fixtures keep non-command spans (`admin`, `jb-rt-crypto`, `--watch`, `use crypto.hybrid`).
// A span is markup when it carries a URL, a pipe, a shell metacharacter, a command word, or a host path.
// A `jb ` span is markup when that span carries a shell metacharacter.
// Host labels, email labels, and the scheme run are length-capped so a dotted string cannot backtrack across the whole text.
const MARKUP_PATTERNS: readonly MarkupPattern[] = [
  { name: "tag", pattern: /<\/?[A-Za-z][^>]*>/ },
  { name: "javascript", pattern: /javascript:/i },
  { name: "event-handler", pattern: /\bon[a-z]+\s*=/i },
  { name: "scheme-url", pattern: /\b[a-z][a-z0-9+.-]{0,32}:\/\//i },
  { name: "script-scheme", pattern: /\b(?:data|vbscript|file):/i },
  { name: "markdown-link", pattern: /\]\(/ },
  { name: "www-host", pattern: /www\./i },
  { name: "email", pattern: /\b[A-Za-z0-9._%+-]{1,64}@(?:[A-Za-z0-9-]{1,63}\.){1,8}[A-Za-z]{2,24}\b/ },
  { name: "foreign-backtick", pattern: /`(?!jb )[^`]*(?:\/\/|[|;&<>$\\]|\b(?:[a-z0-9-]{1,63}\.){1,8}[a-z]{2,24}\/)[^`]*`/ },
  { name: "foreign-command", pattern: /`\s*(?:sudo|rm|curl|wget|bash|sh|zsh|eval|exec|npm|npx|pnpm|yarn|pip3?|cargo|brew|apt(?:-get)?|powershell|pwsh|iwr|irm|nc|ncat|chmod|chown|dd|python3?|node|ssh|scp|docker)\b[^`]*`/i },
  { name: "bare-host-path", pattern: /(?:^|[\s(])(?:\d{1,3}\.){3}\d{1,3}(?::\d+)?\/|\b(?:[a-z0-9-]{1,63}\.){1,8}[a-z]{2,24}\/\S/i },
  { name: "jb-shell-meta", pattern: /`jb [^`]*[|;&<>$\\][^`]*`/ },
];

export const markupRule = (text: string): string | null => MARKUP_PATTERNS.find((rule) => rule.pattern.test(text))?.name ?? null;

// Validate a canonical copy only. The widget that leaves the validator is untouched.
const IGNORED = /[\u00AD\u034F\u061C\u115F\u1160\u17B4\u17B5\u180B-\u180F\u200B-\u200F\u202A-\u202E\u2060-\u206F\u3164\uFE00-\uFE0F\uFEFF\uFFA0]/gu;
const DOTS = /[\u3002\uFF61]/gu;
const canonical = (text: string): string => text.normalize("NFKC").replace(IGNORED, "").replace(DOTS, ".");
const carriesMarkup = (text: string): boolean => markupRule(text) !== null || markupRule(canonical(text)) !== null;

export const markupHit = (text: string): string | null => markupRule(text) ?? markupRule(canonical(text));

const rawMarkup: Rule = (widget) =>
  textsOf(widget)
    .filter((t) => carriesMarkup(t.text))
    .map((t) => rejection(widget, "raw-markup")(`${t.path} carries markup`));

const cli: Rule = (widget) => [
  ...commandsOf(widget).flatMap(cliProblems),
  ...textsOf(widget).flatMap((t) => backtickFlagProblems(t.text)),
].map(rejection(widget, "unknown-cli"));

const demoCommand: Rule = (widget) => {
  if (widget.kind !== "WasmDemo") {
    return [];
  }
  const source = DEMO_SOURCES[widget.demo];
  const builds = widget.command.includes(source) && /--target browser\b/.test(widget.command);
  return builds ? [] : [rejection(widget, "unknown-cli")(`${widget.demo} is built from ${source} with --target browser`)];
};

const abiClaims = (text: string): readonly { readonly major: number; readonly minor: number }[] =>
  [...text.matchAll(/\bABI\s*v?(\d+)\.(\d+)/gi)].map((m) => ({ major: Number(m[1]), minor: Number(m[2]) }));

const abi: Rule = (widget) => {
  const structured = widget.kind === "CapabilityBagInspector" ? [{ major: widget.abiMajor, minor: widget.abiMinor }] : [];
  const prose = textsOf(widget).flatMap((t) => abiClaims(t.text));
  return [...structured, ...prose]
    .filter((claim) => claim.major !== HOST_ABI.major || claim.minor > HOST_ABI.minor)
    .map((claim) => rejection(widget, "abi-mismatch")(`ABI ${claim.major}.${claim.minor} is not contract ${HOST_ABI.major}.${HOST_ABI.minor}`));
};

const diagnostics: Rule = (widget) => {
  const unknown = textsOf(widget)
    .flatMap((t) => [...t.text.matchAll(/\bJB\d{4}\b/g)].map((m) => m[0]))
    .filter((code) => !DIAGNOSTIC_CODES.has(code))
    .map((code) => rejection(widget, "unknown-diagnostic")(`${code} is not in SPEC.md §11.5`));
  return [...unknown, ...explainerMismatch(widget)];
};

const explainerMismatch = (widget: Widget): readonly Rejection[] => {
  if (widget.kind !== "DiagnosticExplainer") {
    return [];
  }
  const truth = EXPLAINERS[widget.code];
  if (truth === undefined) {
    return [rejection(widget, "unknown-diagnostic")(`no ground-truth example for ${widget.code}`)];
  }
  const fields = (["summary", "bad", "fixed", "source"] as const).filter((field) => widget[field] !== truth[field]);
  return fields.map((field) => rejection(widget, "unknown-diagnostic")(`${widget.code}.${field} differs from ${truth.source}`));
};

const unshipped: Rule = (widget) =>
  textsOf(widget)
    .filter((t) => !t.guarded)
    .flatMap((t) => UNSHIPPED.filter((feature) => feature.pattern.test(t.text)).map((feature) => ({ t, feature })))
    .map(({ t, feature }) => rejection(widget, "unshipped-feature")(`${t.path} claims ${feature.id}; see ${feature.source}`));

const PLATFORM = UNVERIFIED_PLATFORMS.join("|");
const RUN_WORD = "runs?|ran|running|verified|tested|executes?|executed|works|supported|ships?";
// A clause: no sentence-ending period, but dots inside words such as ".jb" are fine.
const CLAUSE = "(?:[^.\\n]|\\.\\w)";
const PLATFORM_CLAIM = new RegExp(
  `\\b(?:${RUN_WORD})\\b${CLAUSE}{0,80}\\b(?:${PLATFORM})\\b|\\b(?:${PLATFORM})\\b${CLAUSE}{0,40}\\b(?:${RUN_WORD})\\b`,
  "i",
);

const platforms: Rule = (widget) => {
  const rows =
    widget.kind === "AdapterRecipeDiff"
      ? widget.rows
          .filter((row) => row.status === "verified")
          .filter((row) => !VERIFIED_HOSTS.some((host) => host.lang === row.lang && host.platform === row.platform))
          .map((row) => `${row.lang} on ${row.platform} is not run by a verify script`)
      : [];
  const prose = textsOf(widget)
    .filter((t) => !t.guarded && PLATFORM_CLAIM.test(t.text))
    .map((t) => `${t.path} claims execution on an unverified platform`);
  return [...rows, ...prose].map(rejection(widget, "unverified-platform"));
};

const quoteGrounded = (file: string, quote: string): boolean =>
  SENTENCE_HASHES[file]?.has(fnv1a(normalizeQuote(quote))) ?? false;

const sectionGrounded = (file: string, section: string): boolean => {
  if (file === "SPEC.md") {
    return SPEC_SECTIONS.has(section);
  }
  const headings = HEADINGS[file] ?? [];
  return headings.length === 0 ? section === "" : headings.includes(section);
};

const citations: Rule = (widget) => {
  const cites =
    widget.kind === "Callout" ? widget.cites : widget.kind === "DiagnosticExplainer" ? [widget.source] : [];
  const missing = cites.filter((cite) => !REPO_PATHS.has(cite)).map((cite) => `${cite} is not in the repo`);
  const reference =
    widget.kind === "SpecReference"
      ? [
          ...(REPO_PATHS.has(widget.file) ? [] : [`${widget.file} is not in the repo`]),
          ...(sectionGrounded(widget.file, widget.section) ? [] : [`${widget.section} is not a section of ${widget.file}`]),
          ...(quoteGrounded(widget.file, widget.quote) ? [] : [`quote is not verbatim in ${widget.file}`]),
        ]
      : [];
  return [...missing, ...reference].map(rejection(widget, "ungrounded-citation"));
};

const demoOutput: Rule = (widget) => {
  if (widget.kind !== "WasmDemo") {
    return [];
  }
  const lines = DEMO_EXPECTED[widget.demo].split("\n").filter((line) => line.length > 0);
  return lines.includes(widget.expect)
    ? []
    : [rejection(widget, "wrong-demo-output")(`${widget.demo} never prints ${JSON.stringify(widget.expect)}`)];
};

const RULES: readonly Rule[] = [rawMarkup, cli, demoCommand, abi, diagnostics, unshipped, platforms, citations, demoOutput];

export const validateWidget = (widget: Widget): readonly Rejection[] => RULES.flatMap((rule) => rule(widget));

export const validateDraft = (draft: Draft): Verdict => {
  const shape = parseShape(draft);
  if (!shape.ok) {
    return shape;
  }
  const rejections = validateWidget(shape.widget);
  return rejections.length === 0 ? shape : { ok: false, rejections };
};
