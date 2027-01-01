import AxeBuilder from "@axe-core/playwright";
import { expect, test, wcagTags } from "./landing-helpers.mjs";

test("automated WCAG 2.1 AA scan passes before and after submission", async ({
  page,
}, testInfo) => {
  // Step 1: Load the landing page and scan the initial state with axe-core.
  await page.goto("/");
  for (const state of ["initial", "sample-added"]) {
    // Step 2: For the post-submission state, dismiss optional analytics and submit a demo sample.
    if (state === "sample-added") {
      if ((await page.locator("#analytics-consent").count()) > 0) {
        await page
          .getByRole("button", { name: "Reject optional analytics" })
          .click();
      }
      await page
        .locator("#try")
        .getByRole("button", { name: "Share feedback" })
        .click();
      await page.getByRole("button", { name: "Send sample" }).click();
      await expect(page.locator("#sample-status")).toContainText(
        "Sample note added",
      );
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
