import { expect, test } from "./landing-helpers.mjs";

test("mobile privacy choices and settings stay in the footer flow", async ({
  page,
}) => {
  // Step 1: Open the landing page at 320px and skip if Ahrefs analytics is unconfigured.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const choices = page.locator("#analytics-consent");
  if ((await choices.count()) === 0) {
    test.skip(true, "This build has no Ahrefs key configured.");
  }

  // Step 2: Verify consent choices stay statically positioned inside the footer and focusable.
  await expect(choices).toBeVisible();
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  await expect(choices).toHaveCSS("position", "static");
  expect(
    await choices.evaluate((element) => element.closest("footer") !== null),
  ).toBe(true);
  const consentHeading = page.locator("#analytics-consent-title");
  await consentHeading.focus();
  await expect(consentHeading).toHaveCSS("outline-color", "rgb(71, 118, 49)");

  // Step 3: Reject analytics and verify the Privacy settings button remains static in the footer.
  await page.getByRole("button", { name: "Reject optional analytics" }).click();
  const settings = page.getByRole("button", { name: "Privacy settings" });
  await expect(settings).toBeVisible();
  await expect(settings).toHaveCSS("position", "static");
});
