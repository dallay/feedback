import { expect, test } from '@playwright/test';

test('unknown root app routes return a 404 fallback response', async ({ page }) => {
    // Step 1: Request an unknown route that falls through to the web.rs 404 fallback handler.
    const response = await page.goto('/does-not-exist-root-route-e2e');

    // Step 2: Verify the server responds with HTTP 404 and does not render the owner app shell.
    expect(response?.status()).toBe(404);
    await expect(page.getByRole('button', { name: 'Sign in' })).toHaveCount(0);
});
