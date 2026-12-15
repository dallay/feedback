import { expect, test } from "@playwright/test";

const canonicalOrigin = "https://feedback.profiletailors.com";

test("static previews show the form but never send a production request", async ({
  page,
}) => {
  let requests = 0;
  await page.route("**/api/beta-waitlist", async (route) => {
    requests += 1;
    await route.fulfill({ status: 404 });
  });
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  await expect(
    page.getByRole("heading", {
      name: "Build better products by listening.",
    }),
  ).toBeVisible();
  await page.getByLabel("Email address").fill("preview@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  await expect(page.locator("#beta-status")).toContainText(
    /no request was sent/i,
  );
  expect(requests).toBe(0);
});

test("development preview shows beta access without sending a request", async ({
  page,
  baseURL,
}) => {
  test.skip(
    new URL(baseURL).port !== "4322",
    "The local form preview is available only in the Astro development server.",
  );

  let requests = 0;
  await page.route("**/api/beta-waitlist", async (route) => {
    requests += 1;
    await route.fulfill({ status: 204 });
  });
  await page.goto("/");

  await expect(
    page.getByRole("heading", {
      name: "Build better products by listening.",
    }),
  ).toBeVisible();
  await page.getByLabel("Email address").fill("preview@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  await expect(page.locator("#beta-status")).toContainText(
    /no request was sent/i,
  );
  expect(requests).toBe(0);
});

test("private beta stays hidden until configured, then accepts an email without navigating", async ({
  page,
  baseURL,
}, testInfo) => {
  let available = false;
  let registered;
  // Serve the production build on its canonical origin without touching production.
  await page.route(`${canonicalOrigin}/**`, async (route) => {
    const { pathname, search } = new URL(route.request().url());
    if (pathname !== "/api/beta-waitlist") {
      const response = await route.fetch({
        url: new URL(pathname + search, baseURL).href,
      });
      await route.fulfill({ response });
      return;
    }
    if (route.request().method() === "POST") {
      registered = new URLSearchParams(route.request().postData()).get("email");
      await route.fulfill({ status: 204 });
      return;
    }
    await route.fulfill({ status: available ? 204 : 200 });
  });
  const firstCheck = page.waitForResponse("**/api/beta-waitlist");
  await page.goto(canonicalOrigin);
  await firstCheck;
  await expect(
    page.getByRole("heading", {
      name: "Build better products by listening.",
    }),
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
  await expect(page).toHaveURL(`${canonicalOrigin}/`);
  await expect(email).toHaveValue("");
  await testInfo.attach("After: request confirmation", {
    body: await page.screenshot(),
    contentType: "image/png",
  });
});
