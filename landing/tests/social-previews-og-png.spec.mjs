import { expect, test } from "./landing-helpers.mjs";

test("social previews are in the initial response with a valid local PNG", async ({
  request,
}) => {
  // Step 1: Fetch the initial HTML with a query string and verify canonical Open Graph and Twitter tags.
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

  // Step 2: Fetch the local social preview PNG and verify signature, dimensions, and byte budget.
  const image = await request.get(path);
  expect(image.ok()).toBe(true);
  expect(image.headers()["content-type"]).toContain("image/png");
  const png = await image.body();
  expect(png.subarray(0, 8).toString("hex")).toBe("89504e470d0a1a0a");
  expect(png.readUInt32BE(16)).toBe(1200);
  expect(png.readUInt32BE(20)).toBe(630);
  expect(png.length).toBeLessThan(250_000);
});
