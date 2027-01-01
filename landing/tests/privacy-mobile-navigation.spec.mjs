import { expect, test } from "./landing-helpers.mjs";

test("the privacy page shares the compact mobile navigation", async ({
  page,
}) => {
  // Step 1: Load the privacy page at 320px and wait for fonts to settle.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.evaluate(() => document.fonts.ready);

  // Step 2: Verify compact header, mobile menu links, and zero horizontal overflow.
  const header = page.locator("#top");
  expect(
    await header.evaluate((element) => element.getBoundingClientRect().height),
  ).toBeLessThanOrEqual(88);
  const menuButton = header.getByRole("button", { name: "Menu", exact: true });
  await expect(menuButton).toBeVisible();
  await menuButton.click();
  const menu = page.locator("#primary-navigation");
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("link", { name: "Product" })).toHaveAttribute(
    "href",
    "/#features",
  );
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
  expect(
    await page
      .locator("#footer .footer-nav")
      .evaluate((nav) => nav.scrollWidth <= nav.clientWidth),
  ).toBe(true);

  // Step 3: Follow the Product link back to the landing features anchor.
  await menu.getByRole("link", { name: "Product" }).click();
  await expect(page).toHaveURL(/#features$/);
});
