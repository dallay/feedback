import { readFile } from "node:fs/promises";
import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const wcagTags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"];
const analyticsScript = "https://analytics.ahrefs.com/analytics.js";

test.beforeEach(async ({ page }) => {
  // The rendered script can be present in production builds; never send test visits to Ahrefs.
  await page.route(analyticsScript, (route) =>
    route.request().method() === "GET"
      ? route.fulfill({ contentType: "text/javascript", body: "" })
      : route.abort(),
  );
});

async function ensureConsentMarkup(page) {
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

test("the header stays compact and font loading does not shift content", async ({
  page,
}) => {
  await page.setViewportSize({ width: 412, height: 823 });
  let releaseFonts;
  const waitForFonts = new Promise((resolve) => {
    releaseFonts = resolve;
  });
  await page.route(/\.woff2$/, async (route) => {
    await waitForFonts;
    await route.continue();
  });
  await page.goto("/", { waitUntil: "domcontentloaded" });
  try {
    const menuButton = page
      .locator(".masthead")
      .getByRole("button", { name: "Menu", exact: true });
    await expect(menuButton).toBeVisible();
    const header = page.locator(".masthead");
    const headerHeight = () =>
      header.evaluate((element) => element.getBoundingClientRect().height);
    const initialHeight = await headerHeight();
    expect(initialHeight).toBeLessThanOrEqual(88);
    const before = await page.locator("main").boundingBox();
    releaseFonts();
    await page.evaluate(() => document.fonts.ready);
    const after = await page.locator("main").boundingBox();
    expect(before).not.toBeNull();
    expect(after?.y).toBe(before?.y);
    expect(await headerHeight()).toBeLessThanOrEqual(88);

    await menuButton.click();
    const menu = page.locator("#primary-navigation");
    await expect(menu).toBeVisible();
    await expect(menuButton).toHaveAttribute("aria-expanded", "true");
    const touchTargets = await menu
      .locator("a")
      .evaluateAll((links) =>
        links.map((link) => link.getBoundingClientRect().height),
      );
    expect(touchTargets.every((height) => height >= 44)).toBe(true);

    await page.setViewportSize({ width: 1440, height: 900 });
    await expect(menuButton).toBeHidden();
    await expect(menu.getByRole("link", { name: "Product" })).toBeVisible();
  } finally {
    releaseFonts();
  }
});

test("the privacy page shares the compact mobile navigation", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.evaluate(() => document.fonts.ready);

  const header = page.locator("#top");
  expect(
    await header.evaluate((element) => element.getBoundingClientRect().height),
  ).toBeLessThanOrEqual(88);
  const menuButton = header.getByRole("button", { name: "Menu", exact: true });
  await expect(menuButton).toBeVisible();
  await menuButton.click();
  const menu = page.locator("#primary-navigation");
  await expect(menu).toBeVisible();
  await expect(menu.getByRole("link", { name: "Product" })).toHaveAttribute(
    "href",
    "/#features",
  );
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
  expect(
    await page
      .locator("#footer .footer-nav")
      .evaluate((nav) => nav.scrollWidth <= nav.clientWidth),
  ).toBe(true);
  await menu.getByRole("link", { name: "Product" }).click();
  await expect(page).toHaveURL(/#features$/);
});

test("compact privacy navigation fits with wider fallback text", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.addStyleTag({
    content:
      "#top { font-family: sans-serif; --sans: sans-serif; letter-spacing: 0.12em; }",
  });

  const header = page.locator("#top");
  await header.getByRole("button", { name: "Menu", exact: true }).click();
  const menu = page.locator("#primary-navigation");
  await expect(
    menu.getByRole("link", { name: "Request beta access" }),
  ).toBeVisible();

  for (const selector of [".mast-inner", "#primary-navigation"]) {
    const overflow = await page
      .locator(selector)
      .evaluate((element) => element.scrollWidth - element.clientWidth);
    expect(overflow, selector).toBeLessThanOrEqual(0);
  }
});

test("privacy navigation fits without native popovers", async ({ page }) => {
  await page.addInitScript(() => {
    Reflect.deleteProperty(HTMLElement.prototype, "popover");
  });
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/privacy/");
  await page.evaluate(() => document.fonts.ready);

  const trigger = page.getByRole("button", { name: "Menu", exact: true });
  const menu = page.locator("#primary-navigation");
  await trigger.click();
  await expect(
    menu.getByRole("link", { name: "Request beta access" }),
  ).toBeVisible();
  expect(
    await menu.evaluate((el) => el.getBoundingClientRect().right),
  ).toBeLessThanOrEqual(320);
  expect(
    await menu.evaluate((el) => el.scrollWidth - el.clientWidth),
  ).toBeLessThanOrEqual(0);
  await menu.getByRole("button", { name: "Close menu" }).click();
  await expect(trigger).toBeFocused();
  await expect(menu).toBeHidden();
});

test("reset clears invalid feedback so the default sample can be sent", async ({
  page,
}) => {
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
  await page.keyboard.press("Escape");
  await demo.getByRole("button", { name: "Reset demo" }).click();
  await launcher.click();
  await submit.click();
  await expect(page.locator("#sample-result")).toContainText(
    "The save button stays disabled.",
  );
  await expect(page.locator("#sample-result")).toBeVisible();
});

test("sample is keyboard-operable and stays in the browser", async ({
  page,
}) => {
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

test("landing explains the product and prioritizes beta access", async ({
  page,
}) => {
  await page.goto("/");

  await expect(page).toHaveTitle(/open-source.*website feedback.*widget/i);
  await expect(
    page.getByRole("heading", {
      level: 1,
      name: "Your users have feedback. Make it easy to hear them.",
    }),
  ).toBeVisible();
  await expect(
    page.locator(".hero").getByRole("link", { name: "Request beta access" }),
  ).toHaveAttribute("href", "#private-beta");
  await expect(
    page.locator(".hero").getByRole("link", { name: "Try live demo" }),
  ).toHaveAttribute("href", "#try");
  await expect(page.locator(".hero .hero-actions a")).toHaveCount(2);
  await expect(
    page.getByText(/open source.*self-hostable.*no visitor account/i),
  ).toBeVisible();
  if (page.viewportSize().width < 700) {
    await expect(page.locator(".mobile-product-preview")).toBeVisible();
  } else {
    await expect(page.locator(".product-shot img")).toHaveAttribute(
      "alt",
      /sample workspace inbox/i,
    );
  }
  await expect(
    page.locator(
      '#primary-navigation a[href="https://margindrop.profiletailors.com/login"]',
    ),
  ).toHaveCount(1);
  await expect(
    page
      .locator("footer")
      .getByRole("link", { name: "Privacy policy", exact: true }),
  ).toHaveAttribute("href", "/privacy/");

  const structuredData = await page
    .locator('script[type="application/ld+json"]')
    .allTextContents();
  const types = structuredData.map((value) => JSON.parse(value)["@type"]);
  expect(types).toContain("SoftwareApplication");
  expect(types).toContain("FAQPage");
  await expect(
    page.getByRole("heading", { name: "Questions about Margindrop" }),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", {
      name: "Can visitors send feedback without an account?",
    }),
  ).toBeVisible();
  await expect(
    page.getByText(
      "Yes. Visitors can send a note from the widget without creating an account.",
      { exact: true },
    ),
  ).toBeVisible();
});

test("mobile footer links stay inside a 320px viewport", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");
  await page.evaluate(() => document.fonts.ready);

  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
  const footerNav = page.locator("footer nav");
  const navWidth = await footerNav.evaluate(
    (nav) => nav.scrollWidth <= nav.clientWidth,
  );
  expect(navWidth).toBe(true);
});

test("mobile footer links stay inside a 390px viewport", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");

  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390);
});

test("desktop privacy choices use a compact bottom bar", async ({ page }) => {
  test.skip(page.viewportSize().width < 800, "Desktop layout only.");
  await page.goto("/");

  const consent = await ensureConsentMarkup(page);
  await expect(consent).toBeVisible();
  for (const [width, height] of [
    [1440, 900],
    [1024, 768],
  ]) {
    await page.setViewportSize({ width, height });
    const metrics = await consent.evaluate((element) => {
      const bounds = element.getBoundingClientRect();
      const buttons = [...element.querySelectorAll("button")].map((button) =>
        button.getBoundingClientRect(),
      );
      return {
        left: bounds.left,
        width: bounds.width,
        height: bounds.height,
        bottom: bounds.bottom,
        viewportWidth: window.innerWidth,
        viewportHeight: window.innerHeight,
        buttonTops: buttons.map((button) => button.top),
      };
    });

    expect(metrics.left).toBe(0);
    expect(metrics.width).toBe(metrics.viewportWidth);
    expect(metrics.bottom).toBe(metrics.viewportHeight);
    expect(metrics.height).toBeLessThan(metrics.viewportHeight * 0.12);
    expect(new Set(metrics.buttonTops).size).toBe(1);
  }

  await page.setViewportSize({ width: 768, height: 900 });
  await expect(consent).toHaveCSS("position", "static");
  expect(
    await consent.evaluate((element) => element.closest("footer") !== null),
  ).toBe(true);
});

test("mobile analytics consent stays compact with touch-sized actions", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");
  await page.evaluate(() => document.fonts.ready);

  const consent = await ensureConsentMarkup(page);
  const metrics = await consent.evaluate((element) => {
    const buttons = [...element.querySelectorAll("button")].map((button) => {
      const bounds = button.getBoundingClientRect();
      return { top: bounds.top, height: bounds.height };
    });
    return {
      height: element.getBoundingClientRect().height,
      buttonRows: new Set(buttons.map((button) => button.top)).size,
      minButtonHeight: Math.min(...buttons.map((button) => button.height)),
      documentWidth: document.documentElement.scrollWidth,
      position: getComputedStyle(element).position,
      inFooter: Boolean(element.closest("footer")),
    };
  });

  expect(metrics.height).toBeLessThan(180);
  expect(metrics.buttonRows).toBe(1);
  expect(metrics.minButtonHeight).toBeGreaterThanOrEqual(44);
  expect(metrics.documentWidth).toBeLessThanOrEqual(320);
  expect(metrics.position).toBe("static");
  expect(metrics.inFooter).toBe(true);
});

test("mobile header and footer keep links reachable without overflow", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const header = page.locator(".masthead");
  expect(
    await header.evaluate((element) => element.getBoundingClientRect().height),
  ).toBeLessThanOrEqual(88);
  await expect(page.getByRole("link", { name: "Join beta" })).toBeVisible();
  const menuButton = page
    .locator(".masthead")
    .getByRole("button", { name: "Menu", exact: true });
  await expect(menuButton).toBeVisible();
  await menuButton.click();
  const menu = page.locator("#primary-navigation");
  await expect(menu.getByRole("link", { name: "Product" })).toBeVisible();
  await expect(menu.getByRole("button", { name: "Close menu" })).toBeVisible();
  const menuBounds = await menu.boundingBox();
  expect(menuBounds?.x).toBe(0);
  expect(menuBounds?.y).toBe(0);
  expect(menuBounds?.width).toBe(320);
  expect(menuBounds?.height).toBe(844);
  await menu.getByRole("button", { name: "Close menu" }).click();
  await expect(menu).toBeHidden();
  await expect(menuButton).toHaveAttribute("aria-expanded", "false");
  await menuButton.click();
  await expect(menu).toBeVisible();
  await menu.getByRole("link", { name: "Product" }).click();
  await expect(page).toHaveURL(/#features$/);
  await expect(menu).toBeHidden();

  const footerMetrics = await page.locator("footer nav").evaluate((nav) => {
    const links = [...nav.querySelectorAll("a")];
    const lastLink = links.at(-1).getBoundingClientRect();
    const navBounds = nav.getBoundingClientRect();
    return {
      rowCount: new Set(links.map((link) => link.getBoundingClientRect().top))
        .size,
      lastLinkCenter: lastLink.left + lastLink.width / 2,
      navCenter: navBounds.left + navBounds.width / 2,
    };
  });
  expect(footerMetrics.rowCount).toBeGreaterThanOrEqual(2);
  expect(footerMetrics.lastLinkCenter).toBeGreaterThanOrEqual(
    footerMetrics.navCenter - 120,
  );
  expect(footerMetrics.lastLinkCenter).toBeLessThanOrEqual(
    footerMetrics.navCenter + 120,
  );

  const choices = page.locator("#analytics-consent");
  if ((await choices.count()) > 0 && (await choices.isVisible())) {
    await page
      .getByRole("button", { name: "Reject optional analytics" })
      .click();
    const settings = page.locator("#analytics-settings");
    await expect(settings).toBeVisible();
    await expect(settings).toHaveCSS("position", "static");
    expect(
      await settings.evaluate(
        (button) => getComputedStyle(button).marginInlineStart,
      ),
    ).toBe("0px");
  }

  await page.setViewportSize({ width: 472, height: 1024 });
  const footerRowSizes = await page
    .locator("footer nav a")
    .evaluateAll((links) => {
      const rows = new Map();
      for (const link of links) {
        const top = link.getBoundingClientRect().top;
        rows.set(top, (rows.get(top) ?? 0) + 1);
      }
      return [...rows.values()];
    });
  expect(footerRowSizes.length).toBeGreaterThanOrEqual(2);
  expect(footerRowSizes.every((size) => size > 0)).toBe(true);
});

test("mobile embed snippet scrolls without breaking its URL", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const snippet = page.getByRole("region", {
    name: "Widget embed snippet",
  });
  await expect(snippet).toHaveAttribute("tabindex", "0");
  await expect(snippet.locator("pre")).toHaveCSS("white-space", "pre");
  await expect(snippet.locator("code")).toContainText("/feedback-loader.js");
  const dimensions = await snippet.evaluate((element) => ({
    clientWidth: element.clientWidth,
    scrollWidth: element.scrollWidth,
  }));
  expect(dimensions.scrollWidth).toBeGreaterThan(dimensions.clientWidth);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
});

test("mobile privacy choices and settings stay in the footer flow", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const choices = page.locator("#analytics-consent");
  test.skip(
    (await choices.count()) === 0,
    "This build has no Ahrefs key configured.",
  );

  await expect(choices).toBeVisible();
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
  await expect(choices).toHaveCSS("position", "static");
  expect(
    await choices.evaluate((element) => element.closest("footer") !== null),
  ).toBe(true);
  const consentHeading = page.locator("#analytics-consent-title");
  await consentHeading.focus();
  await expect(consentHeading).toHaveCSS("outline-color", "rgb(71, 118, 49)");

  await page.getByRole("button", { name: "Reject optional analytics" }).click();
  const settings = page.getByRole("button", { name: "Privacy settings" });
  await expect(settings).toBeVisible();
  await expect(settings).toHaveCSS("position", "static");
});

test("mobile product preview keeps key inbox details readable", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 844 });
  await page.goto("/");

  const preview = page.locator(".mobile-product-preview");
  await expect(preview).toBeVisible();
  await expect(
    preview.getByText("The save button stays disabled."),
  ).toBeVisible();
  await expect(preview.getByText("New", { exact: true })).toBeVisible();
  const messageSize = await preview
    .locator(".mobile-message")
    .evaluate((element) =>
      Number.parseFloat(getComputedStyle(element).fontSize),
    );
  expect(messageSize).toBeGreaterThanOrEqual(16);
});

test("privacy notice explains beta requests and feedback data", async ({
  page,
}) => {
  await page.goto("/privacy/");

  await expect(
    page.getByRole("heading", { level: 1, name: "Privacy policy" }),
  ).toBeVisible();
  await expect(page.locator("address")).toContainText("Dallay");
  await expect(page.locator("address").getByRole("link")).toHaveAttribute(
    "href",
    "mailto:contact@profiletailors.com",
  );
  await expect(page.getByText(/self-hosted software/i)).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Beta access requests" }),
  ).toBeVisible();
  await expect(
    page
      .locator('section[aria-labelledby="beta-requests-heading"]')
      .getByText(/older than 90 days/i),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Feedback in the managed beta" }),
  ).toBeVisible();
  await expect(
    page
      .locator('section[aria-labelledby="managed-beta-heading"]')
      .getByText(/manually removes feedback.*older than 90 days/i),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: /Ahrefs Web Analytics/ }),
  ).toHaveAttribute(
    "href",
    "https://help.ahrefs.com/en/articles/10247870-about-ahrefs-web-analytics",
  );
});

test("Pages policy blocks an injected Cloudflare analytics beacon", async ({
  page,
}) => {
  const headers = await readFile(
    new URL("../dist/_headers", import.meta.url),
    "utf8",
  );
  const policy = headers.match(/^ {2}Content-Security-Policy: (.+)$/m)?.[1];
  expect(policy).toBeTruthy();
  let requests = 0;
  await page.route(
    "https://static.cloudflareinsights.com/beacon.min.js",
    (route) => {
      requests += 1;
      return route.fulfill({
        contentType: "application/javascript",
        body: "document.body.dataset.beaconRan = 'yes';",
      });
    },
  );
  await page.route("**/csp-probe", (route) =>
    route.fulfill({
      contentType: "text/html",
      headers: { "content-security-policy": policy },
      body: '<body><script src="https://static.cloudflareinsights.com/beacon.min.js"></script></body>',
    }),
  );
  await page.goto("/csp-probe", { waitUntil: "load" });
  await expect(page.locator("body")).not.toHaveAttribute(
    "data-beacon-ran",
    "yes",
  );
  expect(requests).toBe(0);
});

test("configured analytics waits for consent and respects rejection", async ({
  page,
}) => {
  const analyticsRequests = [];
  page.on("request", (request) => {
    if (request.url().startsWith(analyticsScript)) {
      analyticsRequests.push(request.url());
    }
  });
  await page.goto("/");

  const privacyChoices = page.locator("#analytics-consent");
  test.skip(
    (await privacyChoices.count()) === 0,
    "This build has no Ahrefs key configured.",
  );

  await expect(privacyChoices).toBeVisible();
  expect(analyticsRequests).toEqual([]);
  await page.getByRole("button", { name: "Reject optional analytics" }).click();
  await expect(privacyChoices).toBeHidden();
  const privacySettings = page.getByRole("button", {
    name: "Privacy settings",
  });
  await expect(privacySettings).toBeVisible();
  await expect(privacySettings).toBeFocused();
  await page.reload();
  await expect(privacyChoices).toBeHidden();
  expect(analyticsRequests).toEqual([]);

  await page.getByRole("button", { name: "Privacy settings" }).click();
  await expect(privacyChoices).toBeVisible();
  await page.getByRole("button", { name: "Accept optional analytics" }).click();
  await expect.poll(() => analyticsRequests.length).toBe(1);
  await expect(privacySettings).toBeFocused();
  await page.reload();
  await expect.poll(() => analyticsRequests.length).toBe(2);
  await expect(privacyChoices).toBeHidden();
});

test("automated WCAG 2.1 AA scan passes before and after submission", async ({
  page,
}, testInfo) => {
  await page.goto("/");
  for (const state of ["initial", "sample-added"]) {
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

  test("without JavaScript the demo stays inert and setup guidance remains available", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(page.locator("#sample-form")).toBeHidden();
    await expect(page.locator("#demo-note")).toContainText(
      /nothing is sent or saved/i,
    );
    await expect(
      page.locator('#sample-form button[type="submit"]'),
    ).toBeDisabled();
    await expect(page.locator(".demo-noscript")).toBeVisible();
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
      body: "document.currentScript.dataset.loaded = 'true'; window.addEventListener('margindrop:open', () => document.body.dataset.widgetOpen = 'true');",
    }),
  );
  await page.route("https://untrusted.example/**", (route) => {
    thirdPartyRequests.push(route.request().url());
    return route.abort();
  });

  await page.goto(landing);
  await expect(page.locator("#widget-embed")).toContainText(origin);
  await expect(
    page.locator(`script[src="${app}/feedback-loader.js"]`),
  ).toHaveCount(0);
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

test("the launcher matches the landing before the iframe can send its saved style", async ({
  page,
}) => {
  const local = "http://127.0.0.1:4620";
  const landing = "https://feedback.profiletailors.com";
  const app = "https://margindrop.profiletailors.com";
  const loader = await readFile(
    new URL("../../public/feedback-loader.js", import.meta.url),
    "utf8",
  );
  let releaseFrame;
  const frameGate = new Promise((resolve) => {
    releaseFrame = resolve;
  });
  await page.route(`${landing}/**`, async (route) => {
    if (route.request().method() === "HEAD") {
      await route.fulfill({
        status: 200,
        headers: { "x-margindrop-widget-origin": app },
      });
      return;
    }
    const path = new URL(route.request().url()).pathname;
    await route.fulfill({ response: await page.request.get(local + path) });
  });
  const appearance = {
    button_label_en: "Share feedback",
    button_label_es: null,
    button_background_color: "#ffffff",
    button_text_color: "#000000",
    button_radius: "16",
    button_position: "bottom-right",
    panel_background_color: null,
    panel_text_color: null,
    panel_accent_color: null,
    panel_width: null,
  };
  await page.route(`${app}/feedback-loader.js`, (route) =>
    route.fulfill({ contentType: "text/javascript", body: loader }),
  );
  await page.route(`${app}/api/widget-config/1`, async (route) => {
    await frameGate;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      headers: { "access-control-allow-origin": landing },
      body: JSON.stringify({ appearance }),
    });
  });
  await page.route(`${app}/api/widget-presence/1`, (route) =>
    route.fulfill({
      status: 204,
      headers: { "access-control-allow-origin": landing },
    }),
  );
  await page.route(`${app}/embed/1?**`, async (route) => {
    await frameGate;
    await route.fulfill({
      contentType: "text/html",
      body: `<script>parent.postMessage({type:"feedback:appearance", appearance:${JSON.stringify(
        appearance,
      )}}, ${JSON.stringify(landing)});</script>`,
    });
  });
  const button = page.locator('button[aria-controls="margindrop-widget-1"]');
  try {
    await page.goto(landing, { waitUntil: "domcontentloaded" });
    await expect(button).toBeVisible();
    await expect(page.locator("#live-feedback")).toBeVisible();
    await expect(
      page.locator("#try #live-feedback").locator(button),
    ).toHaveCount(1);
    await expect(button.locator("..")).toHaveCSS("position", "static");
    await expect(button).toHaveCSS("background-color", "rgb(219, 244, 118)");
    await expect(button).toHaveCSS("color", "rgb(27, 44, 37)");
    await expect(button).toHaveCSS("border-radius", "8px");
  } finally {
    releaseFrame();
  }
  await expect(button).toHaveCSS("background-color", "rgb(255, 255, 255)");
  await expect(button).toHaveCSS("border-radius", "16px");
});

test("the public landing has the new brand symbol and its own favicon", async ({
  page,
}) => {
  await page.goto("/");
  const logo = page.getByRole("link", { name: "Margindrop home" }).first();
  await expect(logo.locator("img")).toHaveAttribute("src", "/mark.svg");
  const mark = await page.request.get("/mark.svg");
  expect(mark.ok()).toBe(true);
  expect(await mark.text()).toContain('id="nota-al-margen"');
  await expect(
    page.locator('link[rel="icon"][type="image/svg+xml"]'),
  ).toHaveAttribute("href", "/favicon.svg");
  await expect(page.locator('link[rel="manifest"]')).toHaveCount(0);
});

test("social previews are in the initial response with a valid local PNG", async ({
  request,
}) => {
  const origin = "https://feedback.profiletailors.com";
  const path = "/og/margindrop-landing-v1.png";
  const response = await request.get("/?utm_source=synthetic");
  expect(response.ok()).toBe(true);
  const html = await response.text();
  expect(html).toContain(`property="og:url" content="${origin}/"`);
  expect(html).toContain(`property="og:image" content="${origin}${path}"`);
  expect(html).toContain('property="og:image:width" content="1200"');
  expect(html).toContain('property="og:image:height" content="630"');
  expect(html).toContain('property="og:image:alt" content="');
  expect(html).toContain('name="twitter:card" content="summary_large_image"');
  expect(html).toContain(`name="twitter:image" content="${origin}${path}"`);
  expect(html).not.toContain("utm_source=synthetic");

  const image = await request.get(path);
  expect(image.ok()).toBe(true);
  expect(image.headers()["content-type"]).toContain("image/png");
  const png = await image.body();
  expect(png.subarray(0, 8).toString("hex")).toBe("89504e470d0a1a0a");
  expect(png.readUInt32BE(16)).toBe(1200);
  expect(png.readUInt32BE(20)).toBe(630);
  expect(png.length).toBeLessThan(250_000);
});
