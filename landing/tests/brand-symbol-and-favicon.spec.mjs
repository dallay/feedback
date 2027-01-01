import { expect, test } from "./landing-helpers.mjs";

test("the public landing has the new brand symbol and its own favicon", async ({
  page,
}) => {
  // Step 1: Load the landing page and verify the brand logo image source.
  await page.goto("/");
  const logo = page.getByRole("link", { name: "Margindrop home" }).first();
  await expect(logo.locator("img")).toHaveAttribute("src", "/mark.svg");

  // Step 2: Verify mark.svg, favicon link, and absence of a web manifest link.
  const mark = await page.request.get("/mark.svg");
  expect(mark.ok()).toBe(true);
  expect(await mark.text()).toContain('id="nota-al-margen"');
  await expect(
    page.locator('link[rel="icon"][type="image/svg+xml"]'),
  ).toHaveAttribute("href", "/favicon.svg");
  await expect(page.locator('link[rel="manifest"]')).toHaveCount(0);
});
