import { analyticsScript, expect, test } from "./landing-helpers.mjs";

test("configured analytics waits for consent and respects rejection", async ({
  page,
}) => {
  // Step 1: Track Ahrefs analytics requests and open the landing page.
  const analyticsRequests = [];
  page.on("request", (request) => {
    if (request.url().startsWith(analyticsScript)) {
      analyticsRequests.push(request.url());
    }
  });
  await page.goto("/");

  const privacyChoices = page.locator("#analytics-consent");
  if ((await privacyChoices.count()) === 0) {
    test.skip(true, "This build has no Ahrefs key configured.");
  }

  // Step 2: Verify analytics stays unloaded before consent and after rejecting.
  await expect(privacyChoices).toBeVisible();
  expect(analyticsRequests).toEqual([]);
  await page.getByRole("button", { name: "Reject optional analytics" }).click();
  await expect(privacyChoices).toBeHidden();
  const privacySettings = page.getByRole("button", {
    name: "Privacy settings",
  });
  await expect(privacySettings).toBeVisible();
  await expect(privacySettings).toBeFocused();
  await page.reload();
  await expect(privacyChoices).toBeHidden();
  expect(analyticsRequests).toEqual([]);

  // Step 3: Reopen privacy settings, accept analytics, and confirm it loads across reloads.
  await page.getByRole("button", { name: "Privacy settings" }).click();
  await expect(privacyChoices).toBeVisible();
  await page.getByRole("button", { name: "Accept optional analytics" }).click();
  await expect.poll(() => analyticsRequests.length).toBe(1);
  await expect(privacySettings).toBeFocused();
  await page.reload();
  await expect.poll(() => analyticsRequests.length).toBe(2);
  await expect(privacyChoices).toBeHidden();
});
