import { defineConfig, envField } from "astro/config";

export default defineConfig({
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
});
