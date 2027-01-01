import { expect, test } from './owner-auth.js';
import { appUrl } from './widget-host.js';

test('owner guided tour keeps its popover within a mobile viewport', async ({ page }) => {
    // Step 1: Open the owner dashboard and advance the guided tour to project installation.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);

    const popover = page.locator('.driver-popover');
    await expect(popover).toBeVisible();
    await page.locator('.driver-popover-next-btn').click();
    await expect(page).toHaveURL(/\/projects$/);
    await page.locator('.driver-popover-next-btn').click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    await expect(popover).toContainText('Set up the widget');

    // Step 2: Resize to a mobile viewport and verify the popover stays within horizontal bounds.
    await page.setViewportSize({ width: 390, height: 844 });
    await expect
        .poll(async () =>
            popover.evaluate((element) => {
                const { left, right } = element.getBoundingClientRect();

                return left >= 0 && right <= document.documentElement.clientWidth;
            }),
        )
        .toBe(true);
});
