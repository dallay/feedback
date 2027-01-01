import { expect, test } from "./landing-helpers.mjs";

test("mobile product preview keeps key inbox details readable", async ({
  page,
}) => {
  // Step 1: Open the landing page at 320px width.
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  // Step 2: Verify mobile preview visibility, sample message/status, and readable 16px+ font size.
  const preview = page.locator(".mobile-product-preview");
  await expect(preview).toBeVisible();
  await expect(
    preview.getByText("The save button stays disabled."),
  ).toBeVisible();
  await expect(preview.getByText("New", { exact: true })).toBeVisible();
  const messageSize = await preview
    .locator(".mobile-message")
    .evaluate((element) =>
      Number.parseFloat(getComputedStyle(element).fontSize),
    );
  expect(messageSize).toBeGreaterThanOrEqual(16);
});
