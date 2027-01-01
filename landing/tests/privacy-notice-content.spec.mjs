import { expect, test } from "./landing-helpers.mjs";

test("privacy notice explains beta requests and feedback data", async ({
  page,
}) => {
  // Step 1: Open the privacy policy page.
  await page.goto("/privacy/");

  // Step 2: Verify heading, operator contact details, retention policies, and analytics link.
  await expect(
    page.getByRole("heading", { level: 1, name: "Privacy policy" }),
  ).toBeVisible();
  await expect(page.locator("address")).toContainText("Dallay");
  await expect(page.locator("address").getByRole("link")).toHaveAttribute(
    "href",
    "mailto:contact@profiletailors.com",
  );
  await expect(page.getByText(/self-hosted software/i)).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Beta access requests" }),
  ).toBeVisible();
  await expect(
    page
      .locator('section[aria-labelledby="beta-requests-heading"]')
      .getByText(/older than 90 days/i),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Feedback in the managed beta" }),
  ).toBeVisible();
  await expect(
    page
      .locator('section[aria-labelledby="managed-beta-heading"]')
      .getByText(/manually removes feedback.*older than 90 days/i),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: /Ahrefs Web Analytics/ }),
  ).toHaveAttribute(
    "href",
    "https://help.ahrefs.com/en/articles/10247870-about-ahrefs-web-analytics",
  );
});
