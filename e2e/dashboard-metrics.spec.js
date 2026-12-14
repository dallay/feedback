import { expect, test } from '@playwright/test';

test.use({ viewport: { width: 1440, height: 1000 } });

test('workspace metrics preserve their period when inbox filters change and fit mobile', async ({ page, request }) => {
    await page.addInitScript(() => {
        window.localStorage.setItem('feedback.locale', 'en');
        window.localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
    const submission = await request.post('/api/feedback/' + process.env.E2E_PROJECT_ID, {
        headers: { origin: 'http://127.0.0.1:4173' },
        data: { message: 'A synthetic dashboard report' },
    });
    expect(submission.ok()).toBe(true);
    await page.goto('/login');
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL(/\/dashboard$/);

    const overview = page.getByRole('region', { name: 'Workspace overview' });
    await expect(overview.getByRole('group', { name: 'Metrics period' })).toBeVisible();
    await expect(overview.getByRole('button', { name: '30 days' })).toHaveAttribute('aria-pressed', 'true');
    await overview.getByRole('button', { name: '7 days' }).click();
    await expect(page).toHaveURL(/days=7/);
    await expect(overview.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true');
    await overview.getByText('View daily counts').click();
    await expect(overview.getByRole('row')).toHaveCount(8);
    await overview.getByText('View daily counts').click();

    await page.getByRole('searchbox').fill('No such report xyz');
    await page.getByRole('button', { name: 'Search', exact: true }).click();
    await expect(page).toHaveURL(/search=No/);
    await expect(overview.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true');
    await expect(overview.getByText('View daily counts')).toBeVisible();

    await page.goto('/dashboard?days=30');
    await page.screenshot({ path: '.tmp/dashboard-evidence/after-desktop.png', fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(overview.getByRole('button', { name: '90 days' })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const axisEnd = await overview.locator('[data-dashboard-axis] span').last().boundingBox();
    expect(axisEnd).not.toBeNull();
    expect(axisEnd.x + axisEnd.width).toBeLessThan(390);
    await expect(overview.getByRole('link', { name: 'Jump to messages' })).toHaveAttribute(
        'href',
        '#dashboard-messages',
    );

    await page.screenshot({ path: '.tmp/dashboard-evidence/after-mobile.png', fullPage: true });
});
