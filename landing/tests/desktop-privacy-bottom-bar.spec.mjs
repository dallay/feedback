import { ensureConsentMarkup, expect, test } from "./landing-helpers.mjs";

test("desktop privacy choices use a compact bottom bar", async ({ page }) => {
  // Step 1: Skip on mobile projects and load the landing page on desktop.
  test.skip(page.viewportSize().width < 800, "Desktop layout only.");
  await page.goto("/");

  // Step 2: Ensure consent markup is present and verify bottom-bar layout at desktop viewports.
  const consent = await ensureConsentMarkup(page);
  await expect(consent).toBeVisible();
  for (const [width, height] of [
    [1440, 900],
    [1024, 768],
  ]) {
    await page.setViewportSize({ width, height });
    const metrics = await consent.evaluate((element) => {
      const bounds = element.getBoundingClientRect();
      const buttons = [...element.querySelectorAll("button")].map((button) =>
        button.getBoundingClientRect(),
      );
      return {
        left: bounds.left,
        width: bounds.width,
        height: bounds.height,
        bottom: bounds.bottom,
        viewportWidth: window.innerWidth,
        viewportHeight: window.innerHeight,
        buttonTops: buttons.map((button) => button.top),
      };
    });

    expect(metrics.left).toBe(0);
    expect(metrics.width).toBe(metrics.viewportWidth);
    expect(metrics.bottom).toBe(metrics.viewportHeight);
    expect(metrics.height).toBeLessThan(metrics.viewportHeight * 0.12);
    expect(new Set(metrics.buttonTops).size).toBe(1);
  }

  // Step 3: Verify the consent bar returns to static footer flow at tablet widths.
  await page.setViewportSize({ width: 768, height: 900 });
  await expect(consent).toHaveCSS("position", "static");
  expect(
    await consent.evaluate((element) => element.closest("footer") !== null),
  ).toBe(true);
});
