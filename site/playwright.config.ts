import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

const siteDir = fileURLToPath(new URL(".", import.meta.url));
const previewUrl = process.env.SITE_URL ?? "http://127.0.0.1:4173";

const viewports = [
  { name: "desktop-1440", width: 1440, height: 900 },
  { name: "desktop-1280", width: 1280, height: 720 },
  { name: "mobile-360", width: 360, height: 640 },
  { name: "mobile-390", width: 390, height: 844 },
] as const;

const browsers = ["chromium", "webkit"] as const;

const launchedPreview = process.env.SITE_URL
  ? undefined
  : {
      command: "npm run build && node scripts/serve-dist.mjs",
      cwd: siteDir,
      url: previewUrl,
      reuseExistingServer: !process.env.CI,
      timeout: 180_000,
    };

export default defineConfig({
  testDir: join(siteDir, "e2e"),
  testMatch: "**/landing.spec.ts",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: 0,
  reporter: [["line"]],
  timeout: 120_000,
  use: {
    baseURL: previewUrl,
    headless: true,
    reducedMotion: "no-preference",
    trace: "off",
  },
  webServer: launchedPreview,
  projects: browsers.flatMap((browserName) =>
    viewports.map((viewport) => ({
      name: `${browserName}-${viewport.name}`,
      use: {
        browserName,
        viewport: { width: viewport.width, height: viewport.height },
      },
    })),
  ),
});
