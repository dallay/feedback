import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

// Exercise the exact SVGO dependency Astro resolves, not a separately installed copy.
const require = createRequire(import.meta.url);
const fromAstro = createRequire(require.resolve("astro/package.json"));
const { optimize } = await import(
  pathToFileURL(fromAstro.resolve("svgo")).href
);
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><style>g > .shape:nth-child(1){fill:#25a660} .shape + rect {stroke:#080}</style><defs><linearGradient id="gradient"><stop stop-color="#abc"/></linearGradient></defs><g aria-label="group"><rect class="shape" width="10" height="10" fill="url(#gradient)"/><rect class="shape" x="10" y="10" width="10" height="10"/><g visibility="hidden"><path visibility="visible" d="M0 0L10 10"/></g></g></svg>`;

test("SVGO default optimization preserves CSS selectors and visible shapes", () => {
  const { data } = optimize(svg);
  assert.match(data, /style="fill:#25a660"/);
  assert.match(data, /style="stroke:#080"/);
  assert.match(data, /visibility="visible"/);
});

test("SVGO selector-specific attribute removal only changes the selected element", () => {
  const { data } = optimize(svg, {
    plugins: [
      {
        name: "removeAttributesBySelector",
        params: {
          selector: "g > rect.shape:nth-child(1)",
          attributes: ["class"],
        },
      },
    ],
  });
  assert.match(data, /<rect width="10" height="10"/);
  assert.match(data, /<rect class="shape" x="10" y="10"/);
});

test("SVGO inlining, gradient conversion, and visibility plugins retain intended styling", () => {
  const { data } = optimize(svg, {
    plugins: ["inlineStyles", "convertOneStopGradients", "removeHiddenElems"],
  });
  assert.match(data, /style="fill:#25a660"/);
  assert.match(data, /style="stroke:#080"/);
  assert.match(data, /visibility="visible"/);
  assert.doesNotMatch(data, /linearGradient/);
});
