import { expect, test } from '@playwright/test';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';

test('owner can configure a signed webhook and view its signing key only once', async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/login`);
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }
    await page.goto(`${appUrl}/projects`);
    await page.getByLabel('Project name').fill('Webhook settings test');
    await page.getByLabel('Website origin').fill('https://customer.example');
    await page.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+$/);

    await expect(page.getByRole('heading', { name: 'Signed webhook' })).toBeVisible();
    await page.getByLabel('HTTPS endpoint URL').fill('https://hooks.example.test/events');
    await page.getByRole('button', { name: 'Save endpoint' }).click();

    const signingKey = page.getByText(/^whsec_[0-9a-f]{64}$/);
    await expect(signingKey).toBeVisible();
    const firstKey = (await signingKey.textContent())?.trim();
    expect(firstKey).toMatch(/^whsec_[0-9a-f]{64}$/);

    await page.getByRole('button', { name: 'Rotate signing key' }).click();
    await expect(signingKey).not.toHaveText(firstKey);
    const rotatedKey = (await signingKey.textContent())?.trim();
    expect(rotatedKey).not.toBe(firstKey);

    await page.getByRole('link', { name: 'Failed deliveries' }).click();
    await expect(page).toHaveURL(/deliveries=failed$/);
    await expect(signingKey).toBeHidden();
    let projectRequests = 0;
    page.on('request', (request) => {
        if (/\/projects\/\d+$/.test(request.url())) {
            projectRequests++;
        }
    });
    await page.goBack();
    await expect(page).toHaveURL(/\/projects\/\d+$/);
    await expect(signingKey).toBeHidden();

    expect(projectRequests).toBe(0);

    await page.reload();
    await expect(signingKey).toBeHidden();
    await page.getByRole('button', { name: 'Disable endpoint' }).click();
    await expect(page.getByText('Disabled', { exact: true })).toBeVisible();
});
