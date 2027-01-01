import { expect, test } from "./landing-helpers.mjs";

test("the header stays compact and font loading does not shift content", async ({
  page,
}) => {
  // Step 1: Hold webfont responses until initial layout measurements are captured.
  await page.setViewportSize({ width: 412, height: 823 });
  let releaseFonts;
  const waitForFonts = new Promise((resolve) => {
    releaseFonts = resolve;
  });
  await page.route(/\.woff2$/, async (route) => {
    await waitForFonts;
    await route.continue();
  });
  await page.goto("/", { waitUntil: "domcontentloaded" });

  try {
    // Step 2: Verify compact header height and zero layout shift after fonts load.
    const menuButton = page
      .locator(".masthead")
      .getByRole("button", { name: "Menu", exact: true });
    await expect(menuButton).toBeVisible();
    const header = page.locator(".masthead");
    const headerHeight = () =>
      header.evaluate((element) => element.getBoundingClientRect().height);
    const initialHeight = await headerHeight();
    expect(initialHeight).toBeLessThanOrEqual(88);
    const before = await page.locator("main").boundingBox();
    releaseFonts();
    await page.evaluate(() => document.fonts.ready);
    const after = await page.locator("main").boundingBox();
    expect(before).not.toBeNull();
    expect(after?.y).toBe(before?.y);
    expect(await headerHeight()).toBeLessThanOrEqual(88);

    // Step 3: Verify mobile menu touch targets and desktop header transition.
    await menuButton.click();
    const menu = page.locator("#primary-navigation");
    await expect(menu).toBeVisible();
    await expect(menuButton).toHaveAttribute("aria-expanded", "true");
    const touchTargets = await menu
      .locator("a")
      .evaluateAll((links) =>
        links.map((link) => link.getBoundingClientRect().height),
      );
    expect(touchTargets.every((height) => height >= 44)).toBe(true);

    await page.setViewportSize({ width: 1440, height: 900 });
    await expect(menuButton).toBeHidden();
    await expect(menu.getByRole("link", { name: "Product" })).toBeVisible();
  } finally {
    releaseFonts();
  }
});
