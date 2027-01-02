import { expect, test } from '@playwright/test';

test('unknown root app routes return a 404 fallback response', async ({ page }) => {
    let responseStatus;

    await test.step('Request an unknown route that falls through to the 404 fallback handler', async () => {
        const response = await page.goto('/does-not-exist-root-route-e2e');
        responseStatus = response?.status();
    });

    await test.step('Verify the server responds with HTTP 404 and does not render the owner app shell', async () => {
        expect(responseStatus).toBe(404);
        await expect(page).toHaveURL(/\/does-not-exist-root-route-e2e$/);
        await expect(page.getByRole('button', { name: 'Sign in' })).toHaveCount(0);
    });
});
