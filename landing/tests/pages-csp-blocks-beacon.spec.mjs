import { readFile } from "node:fs/promises";
import { expect, test } from "./landing-helpers.mjs";

test("Pages policy blocks an injected Cloudflare analytics beacon", async ({
  page,
}) => {
  // Step 1: Read the built Content-Security-Policy header from dist/_headers.
  const headers = await readFile(
    new URL("../dist/_headers", import.meta.url),
    "utf8",
  );
  const policy = headers.match(/^ {2}Content-Security-Policy: (.+)$/m)?.[1];
  expect(policy).toBeTruthy();

  // Step 2: Serve a probe document with that CSP attempting to load Cloudflare's beacon.
  let requests = 0;
  await page.route(
    "https://static.cloudflareinsights.com/beacon.min.js",
    (route) => {
      requests += 1;
      return route.fulfill({
        contentType: "application/javascript",
        body: "document.body.dataset.beaconRan = 'yes';",
      });
    },
  );
  await page.route("**/csp-probe", (route) =>
    route.fulfill({
      contentType: "text/html",
      headers: { "content-security-policy": policy },
      body: '<body><script src="https://static.cloudflareinsights.com/beacon.min.js"></script></body>',
    }),
  );

  // Step 3: Confirm the browser blocked the injected beacon script.
  await page.goto("/csp-probe", { waitUntil: "load" });
  await expect(page.locator("body")).not.toHaveAttribute(
    "data-beacon-ran",
    "yes",
  );
  expect(requests).toBe(0);
});
