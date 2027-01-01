import { analyticsScript, expect, test } from "./landing-helpers.mjs";

test("sample is keyboard-operable and stays in the browser", async ({
  page,
}) => {
  // Step 1: Record all network requests and load the landing page without horizontal overflow.
  const requests = [];
  page.on("request", (request) =>
    requests.push([request.method(), request.url(), request.resourceType()]),
  );
  await page.goto("/");
  if ((await page.locator("#analytics-consent").count()) > 0) {
    await page
      .getByRole("button", { name: "Reject optional analytics" })
      .click();
  }
  const startupRequestCount = requests.length;
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize().width);

  // Step 2: Navigate to the live demo and open the sample widget using the keyboard.
  const sampleLink = page.getByRole("link", { name: "Try live demo" });
  await sampleLink.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#try$/);

  const launcher = page
    .locator("#try")
    .getByRole("button", { name: "Share feedback", exact: true });
  await launcher.focus();
  await page.keyboard.press("Enter");
  await expect(launcher).toHaveAttribute("aria-expanded", "true");

  // Step 3: Verify whitespace is rejected, then submit a valid keyboard sample.
  const input = page.getByLabel("Your feedback");
  const submit = page.getByRole("button", { name: "Send sample" });
  await expect(submit).toBeVisible();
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
  await expect(result).toBeVisible();
  await expect(result).toContainText(example);
  await expect(result).toContainText("Question");
  await expect(page.locator("#sample-status")).toContainText(example);
  await expect(page.locator("#sample-status")).toContainText(
    /nothing was sent or saved/i,
  );

  // Step 4: Reset the demo and confirm no external or mutating requests occurred.
  await page.getByRole("button", { name: "Reset demo" }).click();
  await expect(result).toBeHidden();
  await expect(launcher).toHaveAttribute("aria-expanded", "false");
  await expect(input).toHaveValue("The save button stays disabled.");
  const localOrigin = new URL(page.url()).origin;
  expect(
    requests.filter(([method, url, type], index) => {
      if (
        index < startupRequestCount &&
        method === "GET" &&
        type === "script" &&
        url === analyticsScript
      ) {
        return false;
      }
      return (
        new URL(url).origin !== localOrigin ||
        (method !== "GET" && !(method === "HEAD" && url === `${localOrigin}/`))
      );
    }),
  ).toEqual([]);
});
