#!/usr/bin/env node
// Computes CSP sha256 sources for every inline <script> in an HTML file.
// check: exits 1 when the file's hashes differ from config/inline-script-hashes.json.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const INLINE_SCRIPT = /<script(?![^>]*\bsrc=)[^>]*>([\s\S]*?)<\/script>/gi;
const CONFIG_PATH = fileURLToPath(new URL("../config/inline-script-hashes.json", import.meta.url));

export const cspHash = (body) => `sha256-${createHash("sha256").update(body, "utf8").digest("base64")}`;

export const inlineScriptHashes = (html) => [...html.matchAll(INLINE_SCRIPT)].map((match) => cspHash(match[1]));

const sameSet = (left, right) =>
  left.length === right.length && left.every((hash) => right.includes(hash));

const commands = {
  print: (actual) => {
    console.log(JSON.stringify(actual, null, 2));
    return 0;
  },
  check: (actual) => {
    const expected = JSON.parse(readFileSync(CONFIG_PATH, "utf8")).hashes;
    const ok = sameSet(actual, expected);
    const report = ok ? "CSP inline-script hashes match." : `CSP hash drift. expected ${JSON.stringify(expected)} actual ${JSON.stringify(actual)}`;
    (ok ? console.log : console.error)(report);
    return ok ? 0 : 1;
  },
};

const main = ([command = "check", htmlPath = "../dist/index.html"]) => {
  const run = commands[command];
  const usage = () => {
    console.error("usage: inline-script-hashes.mjs <print|check> <path/to/index.html>");
    return 2;
  };
  return run ? run(inlineScriptHashes(readFileSync(htmlPath, "utf8"))) : usage();
};

const invokedDirectly = process.argv[1] === fileURLToPath(import.meta.url);
if (invokedDirectly) process.exit(main(process.argv.slice(2)));
