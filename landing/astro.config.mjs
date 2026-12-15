import { fileURLToPath } from "node:url";
import { defineConfig, envField } from "astro/config";

export default defineConfig({
  site: "https://feedback.profiletailors.com",
  output: "static",
  env: {
    schema: {
      AHREFS_KEY: envField.string({
        context: "client",
        access: "public",
        optional: true,
      }),
      AHREFS_VERIFICATION: envField.string({
        context: "client",
        access: "public",
        optional: true,
      }),
    },
  },
  vite: {
    server: {
      fs: {
        allow: [fileURLToPath(new URL("../", import.meta.url))],
      },
    },
  },
});
