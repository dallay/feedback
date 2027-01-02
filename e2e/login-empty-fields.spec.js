import { expect, test } from '@playwright/test';

test('empty login submission is blocked by native validation and stays on /login', async ({ page }) => {
    const loginPosts = [];

    await test.step('Open the /login page and monitor POST requests', async () => {
        await page.addInitScript(() => {
            localStorage.setItem('feedback.locale', 'en');
        });
        page.on('request', (request) => {
            if (request.method() === 'POST' && new URL(request.url()).pathname === '/login') {
                loginPosts.push(request.url());
            }
        });
        await page.goto('/login');
        await expect(page.getByLabel('Email')).toBeVisible();
    });

    await test.step('Click Sign in without entering email or password', async () => {
        await page.getByRole('button', { name: 'Sign in' }).click();
    });

    await test.step('Verify required field validation blocks submission', async () => {
        const emailMissing = await page.locator('#email').evaluate((el) => el.validity.valueMissing);
        const passwordMissing = await page.locator('#password').evaluate((el) => el.validity.valueMissing);
        expect(emailMissing).toBe(true);
        expect(passwordMissing).toBe(true);
        expect(loginPosts).toEqual([]);
        await expect(page).toHaveURL(/\/login$/);
    });
});
