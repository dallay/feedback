import { expect, test } from "./landing-helpers.mjs";

test("embed shows the configured HTTPS origin without rebuilding", async ({
  page,
}) => {
  // Step 1: Stub HEAD requests with a runtime widget origin header.
  let origin = "https://widgets-one.example";
  await page.route("**/", async (route) => {
    if (route.request().method() !== "HEAD") {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      headers: { "x-margindrop-widget-origin": origin },
    });
  });

  // Step 2: Verify the snippet adopts the first configured origin.
  const snippet = page.locator("#widget-embed");
  await page.goto("/");
  await expect(snippet).toContainText(
    "https://widgets-one.example/feedback-loader.js",
  );

  // Step 3: Change the header origin, reload, and verify the snippet updates without loading scripts.
  origin = "https://widgets-two.example";
  await page.reload();
  await expect(snippet).toContainText(
    "https://widgets-two.example/feedback-loader.js",
  );
  await expect(snippet).toContainText('data-project-id="PROJECT_ID"');
  await expect(page.locator("script[src*='widgets-two.example']")).toHaveCount(
    0,
  );
});
