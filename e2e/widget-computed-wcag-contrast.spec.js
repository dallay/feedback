import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl } from './widget-host.js';

test('enforces computed WCAG contrast when only a custom panel background color is configured', async ({ page }) => {
    const projectName = `Dark panel only ${randomUUID()}`;

    // Step 1: Create a project and configure only a dark panel background color.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(projectName);
    await dialog.getByLabel('Website origin').fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const partialProjectId = new URL(page.url()).pathname.split('/').at(-1);

    await page.goto(`${appUrl}/projects/${partialProjectId}?tab=appearance`);
    await page.getByLabel('Panel background color').fill('#18181b');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const measurePanelContrast = async (hostPage) => {
        await hostPage.goto(hostUrl(allowedOrigin, partialProjectId));
        await hostPage.getByRole('button', { name: 'Share feedback' }).click();
        const widget = hostPage.frameLocator('iframe[title="Share feedback"]');
        const title = widget.locator('#feedback-widget-title');
        await expect(title).toBeVisible();
        await expect(widget.locator('#feedback-category')).toBeVisible();

        return title.evaluate((titleEl) => {
            const doc = titleEl.ownerDocument;
            const canvas = doc.createElement('canvas');
            canvas.width = 1;
            canvas.height = 1;
            const ctx = canvas.getContext('2d');
            if (!ctx) {
                throw new Error('2D canvas context unavailable');
            }

            const toRgb = (cssColor) => {
                ctx.clearRect(0, 0, 1, 1);
                ctx.fillStyle = cssColor;
                ctx.fillRect(0, 0, 1, 1);
                const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
                return [r, g, b];
            };

            const relativeLuminance = ([r, g, b]) => {
                const channel = (value) => {
                    const normalized = value / 255;
                    return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
                };
                return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
            };

            const ratio = (foreground, background) => {
                const l1 = relativeLuminance(toRgb(foreground));
                const l2 = relativeLuminance(toRgb(background));
                return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
            };

            const card = doc.querySelector('[data-slot="card"]');
            const muted = doc.getElementById('feedback-message-counter');
            const popover = doc.querySelector('#feedback-category option[value="bug"]');
            const ringProbe = doc.createElement('span');
            ringProbe.style.color = 'var(--ring)';
            doc.body.appendChild(ringProbe);
            const ringColor = getComputedStyle(ringProbe).color;
            ringProbe.remove();

            const cardBg = getComputedStyle(card).backgroundColor;
            const popoverBg = getComputedStyle(popover).backgroundColor;

            return {
                cardBackground: cardBg,
                titleContrast: ratio(getComputedStyle(titleEl).color, cardBg),
                mutedContrast: ratio(getComputedStyle(muted).color, cardBg),
                popoverContrast: ratio(getComputedStyle(popover).color, popoverBg),
                ringContrast: ratio(ringColor, cardBg),
            };
        });
    };

    // Step 2: Verify computed WCAG contrast ratios on the dark background.
    const hostPage = await page.context().newPage();
    const darkMetrics = await measurePanelContrast(hostPage);
    expect(darkMetrics.cardBackground).toBe('rgb(24, 24, 27)');
    expect(darkMetrics.titleContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.mutedContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.popoverContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.ringContrast).toBeGreaterThanOrEqual(3);

    // Step 3: Switch to a light gray panel background alone and verify WCAG contrast ratios again.
    await page.getByLabel('Panel background color').fill('#f4f4f5');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const lightMetrics = await measurePanelContrast(hostPage);
    expect(lightMetrics.cardBackground).toBe('rgb(244, 244, 245)');
    expect(lightMetrics.titleContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.mutedContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.popoverContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.ringContrast).toBeGreaterThanOrEqual(3);

    await hostPage.close();
});
