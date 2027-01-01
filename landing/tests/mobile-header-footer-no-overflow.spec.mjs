import { expect, test } from "./landing-helpers.mjs";

test("mobile header and footer keep links reachable without overflow", async ({
  page,
}) => {
  // Step 1: Load the landing page at 320px and verify compact header and full-screen menu drawer.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const header = page.locator(".masthead");
  expect(
    await header.evaluate((element) => element.getBoundingClientRect().height),
  ).toBeLessThanOrEqual(88);
  await expect(page.getByRole("link", { name: "Join beta" })).toBeVisible();
  const menuButton = page
    .locator(".masthead")
    .getByRole("button", { name: "Menu", exact: true });
  await expect(menuButton).toBeVisible();
  await menuButton.click();
  const menu = page.locator("#primary-navigation");
  await expect(menu.getByRole("link", { name: "Product" })).toBeVisible();
  await expect(menu.getByRole("button", { name: "Close menu" })).toBeVisible();
  const menuBounds = await menu.boundingBox();
  expect(menuBounds?.x).toBe(0);
  expect(menuBounds?.y).toBe(0);
  expect(menuBounds?.width).toBe(320);
  expect(menuBounds?.height).toBe(844);

  // Step 2: Verify closing the menu and navigating via a menu anchor link.
  await menu.getByRole("button", { name: "Close menu" }).click();
  await expect(menu).toBeHidden();
  await expect(menuButton).toHaveAttribute("aria-expanded", "false");
  await menuButton.click();
  await expect(menu).toBeVisible();
  await menu.getByRole("link", { name: "Product" }).click();
  await expect(page).toHaveURL(/#features$/);
  await expect(menu).toBeHidden();

  // Step 3: Verify footer link wrapping and static privacy settings placement.
  const footerMetrics = await page.locator("footer nav").evaluate((nav) => {
    const links = [...nav.querySelectorAll("a")];
    const lastLink = links.at(-1).getBoundingClientRect();
    const navBounds = nav.getBoundingClientRect();
    return {
      rowCount: new Set(links.map((link) => link.getBoundingClientRect().top))
        .size,
      lastLinkCenter: lastLink.left + lastLink.width / 2,
      navCenter: navBounds.left + navBounds.width / 2,
    };
  });
  expect(footerMetrics.rowCount).toBeGreaterThanOrEqual(2);
  expect(footerMetrics.lastLinkCenter).toBeGreaterThanOrEqual(
    footerMetrics.navCenter - 120,
  );
  expect(footerMetrics.lastLinkCenter).toBeLessThanOrEqual(
    footerMetrics.navCenter + 120,
  );

  const choices = page.locator("#analytics-consent");
  if ((await choices.count()) > 0 && (await choices.isVisible())) {
    await page
      .getByRole("button", { name: "Reject optional analytics" })
      .click();
    const settings = page.locator("#analytics-settings");
    await expect(settings).toBeVisible();
    await expect(settings).toHaveCSS("position", "static");
    expect(
      await settings.evaluate(
        (button) => getComputedStyle(button).marginInlineStart,
      ),
    ).toBe("0px");
  }

  // Step 4: Verify multi-row footer layout at 472px width as well.
  await page.setViewportSize({ width: 472, height: 1024 });
  const footerRowSizes = await page
    .locator("footer nav a")
    .evaluateAll((links) => {
      const rows = new Map();
      for (const link of links) {
        const top = link.getBoundingClientRect().top;
        rows.set(top, (rows.get(top) ?? 0) + 1);
      }
      return [...rows.values()];
    });
  expect(footerRowSizes.length).toBeGreaterThanOrEqual(2);
  expect(footerRowSizes.every((size) => size > 0)).toBe(true);
});
