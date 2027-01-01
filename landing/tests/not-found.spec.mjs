import { expect, test } from "@playwright/test";

test("unknown landing routes render the custom 404 page with a recovery link", async ({
  page,
}) => {
  await test.step("Navigate to a non-existent landing page path", async () => {
    const response = await page.goto("/this-page-does-not-exist/");
    expect(response?.status()).toBe(404);
  });

  await test.step("Verify the 404 heading and home recovery link render", async () => {
    await expect(
      page.getByRole("heading", { level: 1, name: "Page not found" }),
    ).toBeVisible();
    const homeLink = page.getByRole("link", { name: "Return to Margindrop" });
    await expect(homeLink).toBeVisible();
    await expect(homeLink).toHaveAttribute("href", "/");
  });
});
