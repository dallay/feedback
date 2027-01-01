import { expect, test } from "./landing-helpers.mjs";

test("embed stays an explicit template without a valid HTTPS origin", async ({
  page,
}) => {
  // Step 1: Stub HEAD responses so each candidate origin header can be tested.
  let origin = "";
  await page.route("**/", async (route) => {
    if (route.request().method() !== "HEAD") {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      headers: origin ? { "x-margindrop-widget-origin": origin } : {},
    });
  });

  // Step 2: Verify invalid or non-HTTPS origins leave the explicit placeholder template intact.
  const snippet = page.locator("#widget-embed");
  const invalidOrigins = [
    "",
    "http://widgets.example",
    "https://widgets.example/path",
    "https://widgets.example/?no=1",
  ];
  for (const candidate of invalidOrigins) {
    origin = candidate;
    const checked = page.waitForResponse(
      (response) => response.request().method() === "HEAD",
    );
    await page.goto("/");
    await checked;
    await expect(snippet).toContainText("MARGINDROP_ORIGIN/feedback-loader.js");
    await expect(snippet).not.toContainText("feedback.example.com");
  }
});
