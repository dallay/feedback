import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

const canonical = "https://feedback.profiletailors.com";
const parent = "https://yunielacosta.com";
const parentMarkup = `<iframe title="Margindrop beta" src="${canonical}/beta/embed/" sandbox="allow-forms allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox" style="border:0;width:100%;height:440px"></iframe>`;
const embedPolicy = readFileSync(
  new URL("../public/_headers", import.meta.url),
  "utf8",
).match(/\/beta\/embed\*\n {2}Content-Security-Policy: (.+)/)?.[1];

test("the separate embed accepts a request without passing email to the parent", async ({
  page,
  baseURL,
}, testInfo) => {
  expect(embedPolicy).toContain("frame-ancestors");
  let body;
  let requestOrigin;
  await page.route(parent, (route) =>
    route.fulfill({
      contentType: "text/html",
      body: parentMarkup,
    }),
  );
  await page.route(`${canonical}/**`, async (route) => {
    const { pathname } = new URL(route.request().url());
    if (pathname === "/api/beta-waitlist") {
      if (route.request().method() === "POST") {
        body = route.request().postData();
        requestOrigin = route.request().headers().origin;
      }
      await route.fulfill({ status: 204 });
      return;
    }
    const response = await route.fetch({
      url: new URL(pathname, baseURL).href,
    });
    await route.fulfill({
      response,
      headers: {
        ...response.headers(),
        "content-security-policy": embedPolicy,
      },
    });
  });

  await page.goto(parent);
  const frame = page.frameLocator("iframe");
  const email = frame.getByLabel("Email address");
  await expect(email).toBeVisible();
  await testInfo.attach("After: embeddable signup", {
    body: await page.screenshot(),
    contentType: "image/png",
  });
  await email.fill("embed@example.test");
  await frame.getByRole("button", { name: "Request beta access" }).click();
  const confirmation = frame.getByRole("heading", { name: "Request received" });
  await expect(confirmation).toBeFocused();
  expect(body).toBe("email=embed%40example.test");
  expect(requestOrigin).toBe(canonical);
  await expect(page.locator("body")).not.toContainText("embed@example.test");
});

test("embed preview never sends an access request", async ({ page }) => {
  let calls = 0;
  await page.route("**/api/beta-waitlist", async (route) => {
    calls += 1;
    await route.abort();
  });
  await page.goto("/beta/embed/");
  await page.getByLabel("Email address").fill("preview@example.test");
  await page.getByRole("button", { name: "Request beta access" }).click();
  await expect(page.locator("#beta-status")).toContainText(
    /no request was sent/i,
  );
  expect(calls).toBe(0);
});

test("the configured framing policy blocks an unlisted HTTPS website", async ({
  page,
  baseURL,
}) => {
  const unknown = "https://unlisted.example.test";
  expect(embedPolicy).toContain("frame-ancestors");
  await page.route(unknown, (route) =>
    route.fulfill({ contentType: "text/html", body: parentMarkup }),
  );
  let readinessChecks = 0;
  await page.route(`${canonical}/**`, async (route) => {
    const { pathname } = new URL(route.request().url());
    if (pathname === "/api/beta-waitlist") {
      readinessChecks += 1;
      await route.fulfill({ status: 204 });
      return;
    }
    const response = await route.fetch({
      url: new URL(pathname, baseURL).href,
    });
    await route.fulfill({
      response,
      headers: {
        ...response.headers(),
        "content-security-policy": embedPolicy,
      },
    });
  });
  const blocked = page.waitForEvent("console", {
    predicate: (message) =>
      message.type() === "error" && message.text().includes("frame-ancestors"),
  });
  await page.goto(unknown);
  await blocked;
  await expect(
    page.frameLocator("iframe").getByLabel("Email address"),
  ).toHaveCount(0);
  expect(readinessChecks).toBe(0);
});
