import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:4620";

export default defineConfig({
  testDir: "./tests",
  forbidOnly: !!process.env.CI,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL,
    reducedMotion: "reduce",
    trace: "retain-on-failure",
  },
  projects: [
    { name: "Desktop", use: { viewport: { width: 1440, height: 900 } } },
    { name: "Mobile viewport", use: { viewport: { width: 390, height: 844 } } },
  ],
  webServer: {
    command: "astro preview --host 127.0.0.1 --port 4620",
    env: { ASTRO_PREVIEW_BACKGROUND: "0" },
    url: baseURL,
    reuseExistingServer: false,
  },
});
