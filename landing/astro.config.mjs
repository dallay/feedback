import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sitemap from "@astrojs/sitemap";
import { defineConfig, envField } from "astro/config";

export default defineConfig({
  site: "https://feedback.profiletailors.com",
  output: "static",
  integrations: [
    sitemap({
      filter: (page) =>
        ["/", "/privacy/", "/changelog/", "/es/changelog/"].includes(
          new URL(page).pathname,
        ),
      i18n: { defaultLocale: "en", locales: { en: "en", es: "es" } },
    }),
    {
      name: "legacy-sitemap-alias",
      hooks: {
        "astro:build:done": ({ dir }) => {
          copyFileSync(
            new URL("sitemap-index.xml", dir),
            new URL("sitemap.xml", dir),
          );
        },
      },
    },
  ],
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
