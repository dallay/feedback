import { expect, test } from "./landing-helpers.mjs";

test.use({ javaScriptEnabled: false });

test("without JavaScript the demo stays inert and setup guidance remains available", async ({
  page,
}) => {
  // Step 1: Load the landing page with JavaScript disabled.
  await page.goto("/");

  // Step 2: Verify the interactive demo stays inert while setup guidance and embed template remain visible.
  await expect(page.locator("#sample-form")).toBeHidden();
  await expect(page.locator("#demo-note")).toContainText(
    /nothing is sent or saved/i,
  );
  await expect(
    page.locator('#sample-form button[type="submit"]'),
  ).toBeDisabled();
  await expect(page.locator(".demo-noscript")).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Read the integration guide" }),
  ).toHaveAttribute("href", /#embed-a-project$/);
  await expect(page.locator("#widget-embed")).toContainText(
    "MARGINDROP_ORIGIN/feedback-loader.js",
  );
});
