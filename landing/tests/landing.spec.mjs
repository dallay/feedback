import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const wcagTags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];

test("sample is keyboard-operable and stays in the browser", async ({
  page,
}) => {
  const requests = [];
  page.on("request", (request) =>
    requests.push([request.method(), request.url()]),
  );
  await page.goto("/");
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize().width);

  const sampleLink = page.getByRole("link", { name: "Try the sample" });
  await sampleLink.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#try$/);

  const input = page.getByLabel("Your feedback");
  const submit = page.getByRole("button", { name: "Send sample" });
  await input.fill("   ");
  await submit.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#sample-result")).toBeHidden();

  await page.getByLabel("Category").selectOption("Question");
  const example = "Can I export my notes?";
  await input.fill(example);
  await submit.focus();
  await page.keyboard.press("Enter");
  const result = page.locator("#sample-result");
  await expect(result).toContainText(example);
  await expect(result).toContainText("Question");
  await expect(page.getByRole("status")).toContainText(example);
  const localOrigin = new URL(page.url()).origin;
  expect(
    requests.filter(
      ([method, url]) =>
        new URL(url).origin !== localOrigin ||
        (method !== "GET" && !(method === "HEAD" && url === `${localOrigin}/`)),
    ),
  ).toEqual([]);
});

test("automated WCAG 2.1 AA scan passes before and after submission", async ({
  page,
}, testInfo) => {
  await page.goto("/");
  for (const state of ["initial", "sample-added"]) {
    if (state === "sample-added") {
      await page.getByRole("button", { name: "Send sample" }).click();
      await expect(page.getByRole("status")).toContainText("Sample note added");
    }
    const { violations } = await new AxeBuilder({ page })
      .withTags(wcagTags)
      .analyze();
    await testInfo.attach(`axe-${state}.json`, {
      body: JSON.stringify(violations, null, 2),
      contentType: "application/json",
    });
    expect(
      violations.map(({ id, nodes }) => ({
        id,
        targets: nodes.map(({ target }) => target),
      })),
    ).toEqual([]);
  }
});

test("embed shows the configured HTTPS origin without rebuilding", async ({
  page,
}) => {
  let origin = "https://widgets-one.example";
  await page.route("**/", async (route) => {
    if (route.request().method() !== "HEAD") {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      headers: { "x-margindrop-widget-origin": origin },
    });
  });
  const snippet = page.locator("#widget-embed");
  await page.goto("/");
  await expect(snippet).toContainText(
    "https://widgets-one.example/feedback-loader.js",
  );
  origin = "https://widgets-two.example";
  await page.reload();
  await expect(snippet).toContainText(
    "https://widgets-two.example/feedback-loader.js",
  );
  await expect(snippet).toContainText('data-project-id="PROJECT_ID"');
  await expect(page.locator("script[src*='widgets-two.example']")).toHaveCount(
    0,
  );
});

test("embed stays an explicit template without a valid HTTPS origin", async ({
  page,
}) => {
  let origin = "";
  await page.route("**/", async (route) => {
    if (route.request().method() !== "HEAD") {
      await route.continue();
      return;
    }
    await route.fulfill({
      status: 200,
      headers: origin ? { "x-margindrop-widget-origin": origin } : {},
    });
  });
  const snippet = page.locator("#widget-embed");
  const invalidOrigins = [
    "",
    "http://widgets.example",
    "https://widgets.example/path",
    "https://widgets.example/?no=1",
  ];
  for (const candidate of invalidOrigins) {
    origin = candidate;
    const checked = page.waitForResponse(
      (response) => response.request().method() === "HEAD",
    );
    await page.goto("/");
    await checked;
    await expect(snippet).toContainText("MARGINDROP_ORIGIN/feedback-loader.js");
    await expect(snippet).not.toContainText("feedback.example.com");
  }
});

test.describe("without JavaScript", () => {
  test.use({ javaScriptEnabled: false });

  test("sample cannot submit and documentation remains accessible", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(
      page.getByRole("button", { name: "Send sample" }),
    ).toBeDisabled();
    await expect(
      page.getByRole("link", { name: "Read the integration guide" }),
    ).toHaveAttribute("href", /#embed-a-project$/);
    await expect(page.locator("#widget-embed")).toContainText(
      "MARGINDROP_ORIGIN/feedback-loader.js",
    );
  });
});

test("only the production landing can load the approved widget", async ({
  page,
}) => {
  const local = "http://127.0.0.1:4620";
  const landing = "https://feedback.profiletailors.com";
  const app = "https://margindrop.profiletailors.com";
  let origin = "https://untrusted.example";
  await page.route(`${landing}/**`, async (route) => {
    if (route.request().method() === "HEAD") {
      await route.fulfill({
        status: 200,
        headers: { "x-margindrop-widget-origin": origin },
      });
      return;
    }
    const path = new URL(route.request().url()).pathname;
    await route.fulfill({ response: await page.request.get(local + path) });
  });
  const thirdPartyRequests = [];
  await page.route(`${app}/feedback-loader.js`, (route) =>
    route.fulfill({
      contentType: "text/javascript",
      body: "document.currentScript.dataset.loaded = 'true';",
    }),
  );
  await page.route("https://untrusted.example/**", (route) => {
    thirdPartyRequests.push(route.request().url());
    return route.abort();
  });

  await page.goto(landing);
  await expect(page.locator("#widget-embed")).toContainText(origin);
  await expect(page.locator("script[src*='untrusted.example']")).toHaveCount(0);
  expect(thirdPartyRequests).toEqual([]);

  origin = app;
  await page.reload();
  const script = page.locator(`script[src="${app}/feedback-loader.js"]`);
  await expect(script).toHaveAttribute("data-loaded", "true");
  await expect(script).toHaveAttribute("data-project-id", "1");
  await expect(page.locator("#widget-embed")).toContainText(
    'data-project-id="PROJECT_ID"',
  );
});
