import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { z } from "astro/zod";

const changelog = defineCollection({
  loader: glob({ base: "./src/content/changelog", pattern: "**/*.md" }),
  schema: z
    .object({
      locale: z.enum(["en", "es"]),
      entryId: z
        .string()
        .max(112)
        .regex(/^[a-z0-9]+(?:-[a-z0-9]+)*$/),
      version: z.string().regex(/^\d+\.\d+\.\d+$/),
      date: z.iso.date(),
      title: z.string().min(1).max(100),
      summary: z.string().min(1).max(260),
      category: z.enum(["feature", "improvement", "fix"]),
      screenshot: z.enum(["workspace-overview"]).optional(),
      screenshotAlt: z.string().min(1).max(175).optional(),
    })
    .refine(
      (entry) => Boolean(entry.screenshot) === Boolean(entry.screenshotAlt),
      {
        message: "Screenshots require localized alternative text.",
      },
    ),
});

export const collections = { changelog };
