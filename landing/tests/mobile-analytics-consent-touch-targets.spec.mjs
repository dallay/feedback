import { ensureConsentMarkup, expect, test } from "./landing-helpers.mjs";

test("mobile analytics consent stays compact with touch-sized actions", async ({
  page,
}) => {
  // Step 1: Load the landing page at 320px and wait for fonts to finish loading.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");
  await page.evaluate(() => document.fonts.ready);

  // Step 2: Verify compact height, single-row 44px+ buttons, static position, and no overflow.
  const consent = await ensureConsentMarkup(page);
  const metrics = await consent.evaluate((element) => {
    const buttons = [...element.querySelectorAll("button")].map((button) => {
      const bounds = button.getBoundingClientRect();
      return { top: bounds.top, height: bounds.height };
    });
    return {
      height: element.getBoundingClientRect().height,
      buttonRows: new Set(buttons.map((button) => button.top)).size,
      minButtonHeight: Math.min(...buttons.map((button) => button.height)),
      documentWidth: document.documentElement.scrollWidth,
      position: getComputedStyle(element).position,
      inFooter: Boolean(element.closest("footer")),
    };
  });

  expect(metrics.height).toBeLessThan(180);
  expect(metrics.buttonRows).toBe(1);
  expect(metrics.minButtonHeight).toBeGreaterThanOrEqual(44);
  expect(metrics.documentWidth).toBeLessThanOrEqual(320);
  expect(metrics.position).toBe("static");
  expect(metrics.inFooter).toBe(true);
});
