import { expect, test } from "@playwright/test";

test("private beta stays hidden until configured, then accepts an email without navigating", async ({
  page,
}, testInfo) => {
  let available = false;
  let registered;
  await page.route("**/api/beta-waitlist", async (route) => {
    if (route.request().method() === "POST") {
      registered = new URLSearchParams(route.request().postData()).get("email");
      await route.fulfill({ status: 204 });
      return;
    }
    await route.fulfill({ status: available ? 204 : 503 });
  });
  const firstCheck = page.waitForResponse("**/api/beta-waitlist");
  await page.goto("/");
  await firstCheck;
  await expect(
    page.getByRole("heading", { name: "Want to try Margindrop?" }),
  ).toBeHidden();
  await testInfo.attach("Before: beta unavailable", {
    body: await page.screenshot(),
    contentType: "image/png",
  });

  available = true;
  await page.reload();
  const email = page.getByLabel("Email address");
  await expect(email).toBeVisible();
  await email.fill("tester@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  await expect(page.locator("#beta-status")).toContainText("Request received");
  expect(registered).toBe("tester@example.test");
  await expect(page).toHaveURL("/");
  await expect(email).toHaveValue("");
  await testInfo.attach("After: request confirmation", {
    body: await page.screenshot(),
    contentType: "image/png",
  });
});
