import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test("the public changelog is discoverable, bilingual and accessible", async ({
  page,
}) => {
  await page.route("https://analytics.ahrefs.com/**", (route) =>
    route.fulfill({ contentType: "text/javascript", body: "" }),
  );
  await page.goto("/");
  const nav = page.getByRole("navigation", { name: "Footer", exact: true });
  const entry = nav.getByRole("link", { name: "Changelog", exact: true });
  await expect(entry).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize().width);
  await entry.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/changelog\/$/);
  await expect(
    page.getByRole("heading", { name: "What’s new", exact: true }),
  ).toBeVisible();
  const timeline = page.getByRole("article");
  expect(await timeline.count()).toBeGreaterThanOrEqual(2);
  await expect(timeline.filter({ hasText: "0.4.0" })).toHaveCount(1);
  await expect(page.locator('link[rel="canonical"]')).toHaveAttribute(
    "href",
    "https://feedback.profiletailors.com/changelog/",
  );
  await page.getByRole("link", { name: "Español", exact: true }).click();
  await expect(page).toHaveURL(/\/es\/changelog\/$/);
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await expect(
    page.getByRole("heading", { name: "Novedades", exact: true }),
  ).toBeVisible();
  await expect(
    page.locator('link[rel="alternate"][hreflang="en"]'),
  ).toHaveAttribute("href", "https://feedback.profiletailors.com/changelog/");
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize().width);
  expect(
    (
      await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
        .analyze()
    ).violations,
  ).toEqual([]);
});

test("both feeds publish the same stable release identifiers and permalinks", async ({
  page,
  request,
}) => {
  const en = await request.get("/changelog.json");
  const es = await request.get("/es/changelog.json");
  expect(en.ok()).toBe(true);
  expect(es.ok()).toBe(true);
  expect(en.headers()["content-type"]).toContain("application/json");
  const [english, spanish] = await Promise.all([en.json(), es.json()]);
  expect(english).toMatchObject({ schemaVersion: 1, locale: "en" });
  expect(spanish).toMatchObject({ schemaVersion: 1, locale: "es" });
  expect(english.entries.map(({ id }) => id)).toEqual(
    spanish.entries.map(({ id }) => id),
  );
  expect(english.entries.length).toBeGreaterThanOrEqual(2);
  const dates = english.entries.map(({ date }) => date);
  expect(dates).toEqual([...dates].sort().reverse());
  expect(english.entries.some(({ version }) => version === "0.4.0")).toBe(true);
  for (const [feed, path] of [
    [english, "/changelog/"],
    [spanish, "/es/changelog/"],
  ]) {
    await page.goto(path);
    for (const item of feed.entries) {
      expect(item.version).toMatch(/^\d+\.\d+\.\d+$/);
      expect(item.summary).not.toContain("<");
      expect(item.url).toBe(
        `https://feedback.profiletailors.com${path}#${item.id}`,
      );
      expect(item.id).toMatch(/^release-[a-z0-9-]+$/);
      await expect(page.locator(`#${item.id}`)).toHaveCount(1);
      const entry = page.locator(`article#${item.id}`);
      const headingId = `title-${item.id.slice("release-".length)}`;
      await expect(entry).toHaveAttribute("aria-labelledby", headingId);
      await expect(entry.locator(`h2#${headingId} a`)).toHaveAttribute(
        "href",
        `#${item.id}`,
      );
    }
  }
});
