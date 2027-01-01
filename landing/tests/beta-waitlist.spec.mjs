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
  // Navigate to the landing page and wait for the hero heading and waitlist form to render.
  await page.goto("/");
  await expect(
    page.getByRole("heading", {
      name: "Build better products by listening.",
    }),
  ).toBeVisible();
  await expect(page.locator("#beta-waitlist-form")).toBeVisible();
  const email = page.getByLabel("Email address");
  const submit = page.getByRole("button", { name: "Request beta access" });
  await submit.click();
  await expect(page.locator("#beta-email-error")).toContainText(
    "Enter your email address.",
  );
  await expect(email).toHaveAttribute("aria-invalid", "true");
  await expect(email).toBeFocused();
  await email.fill("not-an-email");
  await expect(page.locator("#beta-email-error")).toBeHidden();
  await submit.click();
  await expect(page.locator("#beta-email-error")).toContainText(
    "Enter a valid email address",
  );
  await email.fill("preview@example.test");
  await submit.click();
  await expect(page.locator("#beta-status")).toContainText(
    /no request was sent/i,
  );
  await expect(page.locator("#beta-status")).not.toHaveCSS(
    "color",
    "rgb(255, 181, 157)",
  );
  expect(requests).toBe(0);
});

test("development preview shows beta access without sending a request", async ({
  page,
}) => {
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
  await expect(page.locator("#beta-waitlist-form")).toBeVisible();
  await page.getByLabel("Email address").fill("preview@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  await expect(page.locator("#beta-status")).toContainText(
    /no request was sent/i,
  );
  expect(requests).toBe(0);
});

test("private beta offers alternatives when unavailable and accepts email when ready", async ({
  page,
  baseURL,
}, testInfo) => {
  let available = false;
  let registered;
  let submissions = 0;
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
      submissions += 1;
      registered = new URLSearchParams(route.request().postData()).get("email");
      await route.fulfill({ status: submissions === 1 ? 503 : 204 });
      return;
    }
    await route.fulfill({ status: available ? 204 : 503 });
  });
  const firstCheck = page.waitForResponse("**/api/beta-waitlist");
  await page.goto(canonicalOrigin);
  await firstCheck;
  await page.locator(".hero a[href='#private-beta']").click();
  const fallback = page.locator("#beta-unavailable");
  await expect(fallback).toBeVisible();
  await expect(fallback).toContainText(
    "Beta requests are temporarily unavailable",
  );
  await expect(
    fallback.getByRole("link", { name: "Try the demo" }),
  ).toHaveAttribute("href", "#try");
  await expect(
    fallback.getByRole("link", { name: "Self-host Margindrop" }),
  ).toHaveAttribute("href", "#self-hosted");
  await expect(page.getByLabel("Email address")).toBeHidden();
  await testInfo.attach("Unavailable: demo and self-hosting", {
    body: await page.screenshot(),
    contentType: "image/png",
  });

  available = true;
  await page.reload();
  const email = page.getByLabel("Email address");
  await expect(email).toBeVisible();
  await expect(fallback).toBeHidden();
  await page.locator(".hero a[href='#private-beta']").click();
  await expect(email).toBeFocused();
  const urlBeforeSubmission = page.url();

  await email.fill("tester@company");
  await page.getByRole("button", { name: "Request beta access" }).click();
  const emailError = page.locator("#beta-email-error");
  await expect(emailError).toHaveText(/Enter a valid email address/);
  await expect(emailError).toBeVisible();
  await expect(email).toHaveAttribute("aria-invalid", "true");
  await expect(email).toBeFocused();
  expect(submissions).toBe(0);

  await email.fill("tester@example.test");
  await expect(emailError).toBeHidden();
  await page.getByRole("button", { name: "Request beta access" }).click();
  const status = page.locator("#beta-status");
  await expect(status).toContainText("Could not save your request");
  await expect(status).toHaveCSS("color", "rgb(255, 181, 157)");
  await expect(email).toHaveValue("tester@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  const confirmation = page.getByRole("heading", { name: "Request received" });
  await expect(confirmation).toBeVisible();
  await expect(confirmation).toBeFocused();
  await expect(page.locator("#beta-waitlist-form button")).toBeDisabled();
  await expect(page.locator("#beta-confirmation")).toBeVisible();
  expect(registered).toBe("tester@example.test");
  await expect(page).toHaveURL(urlBeforeSubmission);
  await expect(email).toBeHidden();
  await page.locator(".hero a[href='#private-beta']").click();
  await expect(confirmation).toBeFocused();
  expect(submissions).toBe(2);
  await testInfo.attach("After: request confirmation", {
    body: await page.screenshot(),
    contentType: "image/png",
  });
});
