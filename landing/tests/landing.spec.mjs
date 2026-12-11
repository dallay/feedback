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
        method !== "GET" || new URL(url).origin !== localOrigin,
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
  });
});
