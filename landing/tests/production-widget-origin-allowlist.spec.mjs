import { expect, test } from "./landing-helpers.mjs";

test("only the production landing can load the approved widget", async ({
  page,
}) => {
  // Step 1: Proxy the canonical landing origin to local preview with an untrusted widget origin header.
  const local = "http://127.0.0.1:4620";
  const landing = "https://feedback.profiletailors.com";
  const app = "https://margindrop.profiletailors.com";
  let origin = "https://untrusted.example";
  await page.route(`${landing}/**`, async (route) => {
    if (route.request().method() === "HEAD") {
      await route.fulfill({
        status: 200,
        headers: { "x-margindrop-widget-origin": origin },
      });
      return;
    }
    const path = new URL(route.request().url()).pathname;
    await route.fulfill({ response: await page.request.get(local + path) });
  });
  const thirdPartyRequests = [];
  await page.route(`${app}/feedback-loader.js`, (route) =>
    route.fulfill({
      contentType: "text/javascript",
      body: "document.currentScript.dataset.loaded = 'true'; window.addEventListener('margindrop:open', () => document.body.dataset.widgetOpen = 'true');",
    }),
  );
  await page.route("https://untrusted.example/**", (route) => {
    thirdPartyRequests.push(route.request().url());
    return route.abort();
  });

  // Step 2: Confirm untrusted origins are shown in the snippet only and never loaded as scripts.
  await page.goto(landing);
  await expect(page.locator("#widget-embed")).toContainText(origin);
  await expect(
    page.locator(`script[src="${app}/feedback-loader.js"]`),
  ).toHaveCount(0);
  await expect(page.locator("script[src*='untrusted.example']")).toHaveCount(0);
  expect(thirdPartyRequests).toEqual([]);

  // Step 3: Switch to the approved app origin, reload, and verify the loader script mounts.
  origin = app;
  await page.reload();
  const script = page.locator(`script[src="${app}/feedback-loader.js"]`);
  await expect(script).toHaveAttribute("data-loaded", "true");
  await expect(script).toHaveAttribute("data-project-id", "1");
  await expect(page.locator("#widget-embed")).toContainText(
    'data-project-id="PROJECT_ID"',
  );
});
