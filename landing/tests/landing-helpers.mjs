import { test as base } from "@playwright/test";

export const wcagTags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];
export const analyticsScript = "https://analytics.ahrefs.com/analytics.js";

export const test = base.extend({
  page: async ({ page }, use) => {
    // The rendered script can be present in production builds; never send test visits to Ahrefs.
    await page.route(analyticsScript, (route) =>
      route.request().method() === "GET"
        ? route.fulfill({ contentType: "text/javascript", body: "" })
        : route.abort(),
    );
    await use(page);
  },
});

export async function ensureConsentMarkup(page) {
  const consent = page.locator("#analytics-consent");
  if ((await consent.count()) === 0) {
    await page.evaluate(() => {
      const footer = document.querySelector("footer .footer-inner");
      if (!footer) throw new Error("The landing footer is missing.");
      footer.insertAdjacentHTML(
        "beforeend",
        `<aside id="analytics-consent" class="analytics-consent" aria-labelledby="analytics-consent-title">
          <div class="analytics-consent-copy">
            <h2 id="analytics-consent-title" tabindex="-1">Optional analytics</h2>
            <p>Ahrefs measures visits and interactions without cookies. See our <a href="/privacy/">privacy policy</a>.</p>
          </div>
          <div class="analytics-consent-actions">
            <button class="button button-ink" type="button" aria-label="Accept optional analytics">Accept</button>
            <button class="button button-ghost" type="button" aria-label="Reject optional analytics">Reject</button>
          </div>
        </aside>`,
      );
    });
  }
  return consent;
}

export { expect } from "@playwright/test";
