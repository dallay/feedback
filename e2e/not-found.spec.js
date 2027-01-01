import { expect, test } from '@playwright/test';

test('unknown application routes return HTTP 404', async ({ page }) => {
    let responseStatus;

    await test.step('Navigate to a non-existent application route', async () => {
        const response = await page.goto('/this-route-does-not-exist-404');
        responseStatus = response?.status();
    });

    await test.step('Verify the server responds with HTTP 404 and does not redirect to /dashboard', async () => {
        expect(responseStatus).toBe(404);
        await expect(page).toHaveURL(/\/this-route-does-not-exist-404$/);
    });
});
