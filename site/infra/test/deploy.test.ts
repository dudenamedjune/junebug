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
    const lines = awsLines(output);
    expect(lines).toEqual([
      expect.stringMatching(/s3 sync .*\/assets s3:\/\/site-bucket\/assets .*--exclude \*\.wasm --cache-control public, max-age=31536000, immutable$/),
      expect.stringMatching(/--include \*\.wasm --content-type application\/wasm --cache-control public, max-age=31536000, immutable$/),
      "+ aws s3api head-object --region us-east-1 --bucket site-bucket --key assets/01-hello-ghi789.wasm --query ContentType --output text",
      "+ aws s3api head-object --region us-east-1 --bucket site-bucket --key assets/pq-browser-def456.wasm --query ContentType --output text",
      expect.stringMatching(/s3 sync .* s3:\/\/site-bucket .*--exclude assets\/\* --exclude index\.html --exclude \*\.map --exclude \.\* --cache-control no-cache, no-store, must-revalidate$/),
      expect.stringMatching(/s3 cp .*index\.html s3:\/\/site-bucket\/index\.html .*--content-type text\/html; charset=utf-8 --cache-control no-cache, no-store, must-revalidate$/),
      "+ aws cloudfront create-invalidation --distribution-id E123 --paths /index.html /",
    ]);
    const root = lines.find((line) => line.includes("--exclude assets/*") && line.includes("--exclude index.html"));
    expect(root).toContain("--exclude *.map");
    expect(root).toContain("--exclude .*");
  });

  it("verifies application/wasm with head-object before index.html upload and invalidation", () => {
    const lines = output.split("\n").filter((line) => line.startsWith("+ "));
    const headLines = lines.filter((line) => line.includes("s3api head-object"));
    expect(headLines).toEqual([
      "+ aws s3api head-object --region us-east-1 --bucket site-bucket --key assets/01-hello-ghi789.wasm --query ContentType --output text",
      "+ aws s3api head-object --region us-east-1 --bucket site-bucket --key assets/pq-browser-def456.wasm --query ContentType --output text",
    ]);
    const lastHead = lines.lastIndexOf(headLines[headLines.length - 1] ?? "");
    const indexUpload = lines.findIndex((line) => line.includes("s3 cp") && line.includes("index.html"));
    const invalidation = lines.findIndex((line) => line.includes("cloudfront create-invalidation"));
    expect(lastHead).toBeGreaterThanOrEqual(0);
    expect(indexUpload).toBeGreaterThan(lastHead);
    expect(invalidation).toBeGreaterThan(lastHead);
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
