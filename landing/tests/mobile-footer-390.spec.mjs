import { expect, test } from "./landing-helpers.mjs";

test("mobile footer links stay inside a 390px viewport", async ({ page }) => {
  // Step 1: Load the landing page at 390px width.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");

  // Step 2: Confirm document width does not exceed the 390px viewport.
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390);
});
