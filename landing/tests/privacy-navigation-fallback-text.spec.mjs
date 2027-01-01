import { expect, test } from "./landing-helpers.mjs";

test("compact privacy navigation fits with wider fallback text", async ({
  page,
}) => {
  // Step 1: Open the privacy page at 320px and apply wider fallback typography.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.addStyleTag({
    content:
      "#top { font-family: sans-serif; --sans: sans-serif; letter-spacing: 0.12em; }",
  });

  // Step 2: Open the mobile navigation menu and verify no horizontal overflow.
  const header = page.locator("#top");
  await header.getByRole("button", { name: "Menu", exact: true }).click();
  const menu = page.locator("#primary-navigation");
  await expect(
    menu.getByRole("link", { name: "Request beta access" }),
  ).toBeVisible();

  for (const selector of [".mast-inner", "#primary-navigation"]) {
    const overflow = await page
      .locator(selector)
      .evaluate((element) => element.scrollWidth - element.clientWidth);
    expect(overflow, selector).toBeLessThanOrEqual(0);
  }
});
