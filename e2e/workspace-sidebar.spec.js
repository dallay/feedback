import { readFileSync } from 'node:fs';
import { expect, test } from './owner-auth.js';
const version = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8').match(/^version = "([^"]+)"$/m)?.[1];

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

    expect(version).toBeTruthy();
    await sidebar.getByRole('button', { name: 'Account menu' }).click();
    const menu = page.getByRole('menu');
    await expect(menu.getByText(`App version v${version}`, { exact: true })).toBeVisible();
    await menu.screenshot({ path: '.tmp/sidebar-evidence/version-desktop.png' });
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Language: EN' }).click();
    await page.getByRole('menuitemradio', { name: /Español/ }).click();

    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Menú de cuenta' }).click();
    await expect(menu.getByText('ci-owner@example.com', { exact: true })).toBeVisible();
    await expect(menu.getByText(`Versión de la aplicación v${version}`, { exact: true })).toBeVisible();
    await menu.screenshot({ path: '.tmp/sidebar-evidence/version-mobile.png' });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({ path: '.tmp/sidebar-evidence/after-mobile.png', fullPage: true });
    await page.getByRole('menuitem', { name: 'Cerrar sesión' }).click();
    await expect(page).toHaveURL(/\/login$/);
});
