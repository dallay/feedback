import { expect, test } from '@playwright/test';

test('invalid login credentials show an accessible field error and stay on /login', async ({ page }) => {
    await test.step('Open the /login page with English locale', async () => {
        await page.addInitScript(() => {
            localStorage.setItem('feedback.locale', 'en');
            localStorage.setItem('feedback.owner-tour.auto-started', '1');
        });
        await page.goto('/login');
        await expect(page.getByLabel('Email')).toBeVisible();
    });

    await test.step('Submit wrong password credentials', async () => {
        await page.getByLabel('Email').fill('ci-owner@example.com');
        await page.getByLabel('Password').fill('wrong-e2e-password-123');
        await page.getByRole('button', { name: 'Sign in' }).click();
    });

    await test.step('Verify login fails with an accessible error and stays on /login', async () => {
        await expect(page).toHaveURL(/\/login$/);
        await expect(page.locator('[aria-invalid="true"]').first()).toBeVisible();
        await expect(page.getByLabel('Password')).toHaveValue('');
    });
});
