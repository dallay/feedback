import playwright from "eslint-plugin-playwright";
import { createPlaywrightEslintConfig } from "../eslint.playwright.shared.mjs";

export default createPlaywrightEslintConfig({
  playwright,
  ignores: ["**/node_modules/**", "**/dist/**"],
  files: ["tests/**/*.mjs", "playwright.config.mjs"],
  specFiles: ["tests/**/*.spec.mjs"],
  legacyFiles: [
    "tests/beta-embed.spec.mjs",
    "tests/beta-waitlist.spec.mjs",
    "tests/changelog.spec.mjs",
    "tests/landing.spec.mjs",
  ],
});
