import { expect, test } from "./landing-helpers.mjs";

test("privacy navigation fits without native popovers", async ({ page }) => {
  // Step 1: Disable native popover support before loading the privacy page at 320px.
  await page.addInitScript(() => {
    Reflect.deleteProperty(HTMLElement.prototype, "popover");
  });
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.evaluate(() => document.fonts.ready);

  // Step 2: Open the menu and verify bounds and overflow stay within 320px.
  const trigger = page.getByRole("button", { name: "Menu", exact: true });
  const menu = page.locator("#primary-navigation");
  await trigger.click();
  await expect(
    menu.getByRole("link", { name: "Request beta access" }),
  ).toBeVisible();
  expect(
    await menu.evaluate((el) => el.getBoundingClientRect().right),
  ).toBeLessThanOrEqual(320);
  expect(
    await menu.evaluate((el) => el.scrollWidth - el.clientWidth),
  ).toBeLessThanOrEqual(0);

  // Step 3: Close the menu and verify focus returns to the trigger.
  await menu.getByRole("button", { name: "Close menu" }).click();
  await expect(trigger).toBeFocused();
  await expect(menu).toBeHidden();
});
