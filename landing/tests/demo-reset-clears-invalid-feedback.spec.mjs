import { expect, test } from "./landing-helpers.mjs";

test("reset clears invalid feedback so the default sample can be sent", async ({
  page,
}) => {
  // Step 1: Open the interactive demo and trigger custom validity with whitespace input.
  await page.goto("/");
  const demo = page.locator("#try");
  const launcher = demo.getByRole("button", {
    name: "Share feedback",
    exact: true,
  });
  const input = demo.getByLabel("Your feedback");
  const submit = demo.getByRole("button", { name: "Send sample" });
  await launcher.click();
  await input.fill("   ");
  await submit.click();
  expect(await input.evaluate((field) => field.validity.customError)).toBe(
    true,
  );

  // Step 2: Reset the demo, reopen, and verify the restored default sample submits cleanly.
  await page.keyboard.press("Escape");
  await demo.getByRole("button", { name: "Reset demo" }).click();
  await launcher.click();
  await submit.click();
  await expect(page.locator("#sample-result")).toContainText(
    "The save button stays disabled.",
  );
  await expect(page.locator("#sample-result")).toBeVisible();
});
