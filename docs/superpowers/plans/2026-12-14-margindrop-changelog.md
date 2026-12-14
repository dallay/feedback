# Margindrop Changelog Implementation Plan

> For agentic workers: Use superpowers:executing-plans.

## Public web PR

1. Add browser contracts for the home link, chronology, paired language
   switching, canonical links and public JSON feed. Run against the baseline
   and capture the previous navigation.
2. Build the bilingual Astro chronology from validated editorial Markdown,
   newest first. Keep stable entry links, Margindrop design tokens and an
   accessible layout. Expose a minimal, static versioned feed per language.
3. Seed only editorial coverage for verified releases. Preserve the technical
   changelog and do not treat a release PR as a deployment receipt.
4. Verify the production build, Biome, Astro types, WCAG, keyboard navigation,
   mobile overflow and same-source feed consistency. Capture the finished UI.

## In-app PR, after the public contract

Add an app-local «What's new» sidebar entry with unseen status and a responsive
dialog. Consume the static feed in the current locale, fall back to a public
link when unavailable, and keep read state local and account-scoped. Do not
ship another database, feed service or separately maintained content copy.
