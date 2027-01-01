import { readFile } from "node:fs/promises";
import { expect, test } from "./landing-helpers.mjs";

test("the launcher matches the landing before the iframe can send its saved style", async ({
  page,
}) => {
  // Step 1: Proxy canonical landing origin and hold the iframe appearance postMessage behind a gate.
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
  await page.route(`${app}/feedback-loader.js`, (route) =>
    route.fulfill({ contentType: "text/javascript", body: loader }),
  );
  await page.route(`${app}/embed/1?**`, async (route) => {
    await frameGate;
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
    await route.fulfill({
      contentType: "text/html",
      body: `<script>parent.postMessage({type:"feedback:appearance", appearance:${JSON.stringify(
        appearance,
      )}}, ${JSON.stringify(landing)});</script>`,
    });
  });

  // Step 2: Verify the launcher initially uses the landing palette while the iframe is pending.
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
    await button.click();
  } finally {
    releaseFrame();
  }

  // Step 3: Verify the launcher adopts the saved iframe appearance once the frame responds.
  await expect(button).toHaveCSS("background-color", "rgb(255, 255, 255)");
  await expect(button).toHaveCSS("border-radius", "16px");
});
