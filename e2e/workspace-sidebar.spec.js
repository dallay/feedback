import { expect, test } from './owner-auth.js';

test('workspace switcher and account menu work with keyboard and fit mobile', async ({ page }) => {
    await page.addInitScript(() => {
        window.localStorage.setItem('feedback.locale', 'en');
        window.localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
    await page.goto('/dashboard');
    const sidebar = page
        .getByRole('complementary')
        .filter({ has: page.getByRole('button', { name: /Switch workspace/ }) });
    const picker = sidebar.getByRole('button', { name: /Switch workspace:/ });
    await picker.focus();
    await picker.press('Enter');
    const active = page.getByRole('menuitem').and(page.locator('[aria-current=true]'));
    await expect(active).toBeVisible();
    await active.press('Enter');
    await expect(page).toHaveURL(/\/w\/[^/]+\/dashboard$/);
    await page.screenshot({ path: '.tmp/sidebar-evidence/after-desktop.png', fullPage: true });

    await page.setViewportSize({ width: 390, height: 844 });
    const account = sidebar.getByRole('button', { name: 'Account menu' });
    await account.click();
    await expect(page.getByText('ci-owner@example.com', { exact: true })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({ path: '.tmp/sidebar-evidence/after-mobile.png', fullPage: true });
    await page.getByRole('menuitem', { name: 'Sign out' }).click();
    await expect(page).toHaveURL(/\/login$/);
});
