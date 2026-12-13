import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const infraDir = fileURLToPath(new URL("..", import.meta.url));
const fixture = fileURLToPath(new URL("./fixtures/index.html@77696f5a", import.meta.url));

const fakeDist = (writeIndex: (indexPath: string) => void): string => {
  const dist = mkdtempSync(join(tmpdir(), "jb-dist-"));
  mkdirSync(join(dist, "assets"));
  writeFileSync(join(dist, "assets", "index-abc123.js"), "");
  writeFileSync(join(dist, "assets", "pq-browser-def456.wasm"), "");
  writeFileSync(join(dist, "assets", "01-hello-ghi789.wasm"), "");
  writeFileSync(join(dist, "favicon.ico"), "");
  writeIndex(join(dist, "index.html"));
  return dist;
};

const dryRun = (dist: string, extraEnv: Record<string, string> = {}): string =>
  execFileSync("bash", ["deploy.sh"], {
    cwd: infraDir,
    env: { ...process.env, DRY_RUN: "1", DIST_DIR: dist, BUCKET: "site-bucket", DISTRIBUTION_ID: "E123", ...extraEnv },
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });

const awsLines = (output: string): readonly string[] => output.split("\n").filter((line) => line.startsWith("+ aws"));

describe("deploy.sh (dry run)", () => {
  const builtDist = fakeDist((indexPath) => copyFileSync(fixture, indexPath));
  const output = dryRun(builtDist);

  it("uploads hashed assets immutable, wasm as application/wasm, then index.html no-cache, then invalidates", () => {
    expect(awsLines(output)).toEqual([
      expect.stringMatching(/s3 sync .*\/assets s3:\/\/site-bucket\/assets .*--exclude \*\.wasm --cache-control public, max-age=31536000, immutable$/),
      expect.stringMatching(/--include \*\.wasm --content-type application\/wasm --cache-control public, max-age=31536000, immutable$/),
      expect.stringMatching(/s3 sync .* s3:\/\/site-bucket .*--exclude assets\/\* --exclude index\.html --cache-control no-cache, no-store, must-revalidate$/),
      expect.stringMatching(/s3 cp .*index\.html s3:\/\/site-bucket\/index\.html .*--content-type text\/html; charset=utf-8 --cache-control no-cache, no-store, must-revalidate$/),
      "+ aws cloudfront create-invalidation --distribution-id E123 --paths /index.html /",
    ]);
  });

  it("verifies application/wasm on every uploaded wasm module", () => {
    const verifyLines = output.split("\n").filter((line) => line.startsWith("+ verify "));
    expect(verifyLines).toEqual([
      "+ verify assets/01-hello-ghi789.wasm is application/wasm",
      "+ verify assets/pq-browser-def456.wasm is application/wasm",
    ]);
  });

  it("keeps old hashed assets unless PRUNE_ASSETS=1", () => {
    expect(output).not.toContain("--delete");
    expect(awsLines(dryRun(builtDist, { PRUNE_ASSETS: "1" }))[0]).toMatch(/ --delete$/);
  });

  it("refuses to deploy when the inline script no longer matches the CSP hash", () => {
    const drifted = fakeDist((indexPath) => writeFileSync(indexPath, "<html><head><script>alert(1)</script></head></html>"));
    expect(() => dryRun(drifted)).toThrow(/inline script changed/);
  });
});
