import { expect, test } from "./landing-helpers.mjs";

test("custom 404 page renders its heading, return link, and fits the viewport", async ({
  page,
}) => {
  // Step 1: Request a nonexistent route and verify a 404 response.
  const response = await page.goto("/missing-landing-route-e2e");
  expect(response?.status()).toBe(404);

  // Step 2: Verify the custom 404 title, heading, return link, and absence of horizontal overflow.
  await expect(page).toHaveTitle("Page not found | Margindrop");
  await expect(
    page.getByRole("heading", { level: 1, name: "Page not found" }),
  ).toBeVisible();
  const returnLink = page.getByRole("link", { name: "Return to Margindrop" });
  await expect(returnLink).toBeVisible();
  await expect(returnLink).toHaveAttribute("href", "/");
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize().width);

  // Step 3: Follow the return link back to the landing home page.
  await returnLink.click();
  await expect(page).toHaveURL(/\/$/);
  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "Your users have feedback. Make it easy to hear them.",
    }),
  ).toBeVisible();
});
