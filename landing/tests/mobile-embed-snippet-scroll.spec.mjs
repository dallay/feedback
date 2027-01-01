import { expect, test } from "./landing-helpers.mjs";

test("mobile embed snippet scrolls without breaking its URL", async ({
  page,
}) => {
  // Step 1: Open the landing page at 320px width.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  // Step 2: Confirm the widget embed region scrolls internally without overflowing the page.
  const snippet = page.getByRole("region", {
    name: "Widget embed snippet",
  });
  await expect(snippet).toHaveAttribute("tabindex", "0");
  await expect(snippet.locator("pre")).toHaveCSS("white-space", "pre");
  await expect(snippet.locator("code")).toContainText("/feedback-loader.js");
  const dimensions = await snippet.evaluate((element) => ({
    clientWidth: element.clientWidth,
    scrollWidth: element.scrollWidth,
  }));
  expect(dimensions.scrollWidth).toBeGreaterThan(dimensions.clientWidth);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
});
