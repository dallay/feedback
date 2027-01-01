import { expect, test } from "./landing-helpers.mjs";

test("mobile footer links stay inside a 320px viewport", async ({ page }) => {
  // Step 1: Load the landing page at 320px and wait for fonts to finish loading.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");
  await page.evaluate(() => document.fonts.ready);

  // Step 2: Confirm document and footer nav stay within 320px width.
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
  const footerNav = page.locator("footer nav");
  const navWidth = await footerNav.evaluate(
    (nav) => nav.scrollWidth <= nav.clientWidth,
  );
  expect(navWidth).toBe(true);
});
