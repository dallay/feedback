import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl, projectId } from './widget-host.js';

test('passive host page defers iframe and Vite chunks, applies cached config, and deduplicates presence', async ({
    page,
}) => {
    const embedRequests = [];
    const assetRequests = [];
    const presenceRequests = [];

    // Step 1: Observe embed, Vite asset, and widget presence requests on a passive host page load.
    page.on('request', (request) => {
        const url = request.url();
        if (url.startsWith(`${appUrl}/embed/${projectId}`)) {
            embedRequests.push(url);
        }
        if (url.startsWith(`${appUrl}/build/assets/`)) {
            assetRequests.push(url);
        }
        if (url === `${appUrl}/api/widget-presence/${projectId}` && request.method() === 'POST') {
            presenceRequests.push(url);
        }
    });

    const firstPresence = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/widget-presence/${projectId}` && response.request().method() === 'POST',
    );
    await page.goto(hostUrl(allowedOrigin));
    const launcher = page.getByRole('button', { name: 'Share feedback' });
    await expect(launcher).toBeVisible();
    expect((await firstPresence).status()).toBe(204);

    // Step 2: Confirm passive load defers iframe and Vite chunks while recording one presence ping.
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(embedRequests).toHaveLength(0);
    expect(assetRequests).toHaveLength(0);
    expect(presenceRequests).toHaveLength(1);

    // Step 3: Reload in the same session, verify the sessionStorage presence key is set, and confirm deduplication.
    const presenceStorageKey = `margindrop:presence:${appUrl}:${projectId}`;
    await page.reload();
    await expect(launcher).toBeVisible();
    await expect
        .poll(() =>
            page.evaluate((key) => {
                const raw = window.sessionStorage.getItem(key);
                return raw !== null && Number.isFinite(Number(raw));
            }, presenceStorageKey),
        )
        .toBe(true);
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(embedRequests).toHaveLength(0);
    expect(assetRequests).toHaveLength(0);
    expect(presenceRequests).toHaveLength(1);

    // Step 4: Dispatch margindrop:open to lazily mount the iframe and load only the standalone widget bundle.
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('margindrop:open')));
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.locator('dialog')).toBeVisible();
    expect(embedRequests).toHaveLength(1);
    expect(assetRequests).toHaveLength(2);
    expect(assetRequests.some((url) => /\/build\/assets\/widget-.*\.js$/.test(url))).toBe(true);
    expect(assetRequests.some((url) => /\/build\/assets\/widget-.*\.css$/.test(url))).toBe(true);
    expect(assetRequests.some((url) => /\/build\/assets\/app-/.test(url))).toBe(false);
});
