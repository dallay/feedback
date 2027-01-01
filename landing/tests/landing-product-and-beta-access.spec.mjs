import { expect, test } from "./landing-helpers.mjs";

test("landing explains the product and prioritizes beta access", async ({
  page,
}) => {
  // Step 1: Load the landing page and verify hero headline and primary calls to action.
  await page.goto("/");

  await expect(page).toHaveTitle(/open-source.*website feedback.*widget/i);
  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "Your users have feedback. Make it easy to hear them.",
    }),
  ).toBeVisible();
  await expect(
    page.locator(".hero").getByRole("link", { name: "Request beta access" }),
  ).toHaveAttribute("href", "#private-beta");
  await expect(
    page.locator(".hero").getByRole("link", { name: "Try live demo" }),
  ).toHaveAttribute("href", "#try");
  await expect(page.locator(".hero .hero-actions a")).toHaveCount(2);
  await expect(
    page.getByText(/open source.*self-hostable.*no visitor account/i),
  ).toBeVisible();

  // Step 2: Verify viewport-appropriate product preview, login link, and privacy footer link.
  if (page.viewportSize().width < 700) {
    await expect(page.locator(".mobile-product-preview")).toBeVisible();
  } else {
    await expect(page.locator(".product-shot img")).toHaveAttribute(
      "alt",
      /sample workspace inbox/i,
    );
  }
  await expect(
    page.locator(
      '#primary-navigation a[href="https://margindrop.profiletailors.com/login"]',
    ),
  ).toHaveCount(1);
  await expect(
    page
      .locator("footer")
      .getByRole("link", { name: "Privacy policy", exact: true }),
  ).toHaveAttribute("href", "/privacy/");

  // Step 3: Verify structured data and FAQ section content.
  const structuredData = await page
    .locator('script[type="application/ld+json"]')
    .allTextContents();
  const types = structuredData.map((value) => JSON.parse(value)["@type"]);
  expect(types).toContain("SoftwareApplication");
  expect(types).toContain("FAQPage");
  await expect(
    page.getByRole("heading", { name: "Questions about Margindrop" }),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", {
      name: "Can visitors send feedback without an account?",
    }),
  ).toBeVisible();
  await expect(
    page.getByText(
      "Yes. Visitors can send a note from the widget without creating an account.",
      { exact: true },
    ),
  ).toBeVisible();
});
