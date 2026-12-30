import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

test.use({ viewport: { width: 1440, height: 1000 } });

test('workspace metrics preserve their period when inbox filters change and fit mobile', async ({ page, request }) => {
    await page.addInitScript(() => {
        window.localStorage.setItem('feedback.locale', 'en');
        window.localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
    const message = 'A synthetic dashboard report ' + randomUUID();
    const searchQuery = encodeURIComponent(message);
    const submission = await request.post('/api/feedback/' + process.env.E2E_PROJECT_ID, {
        headers: { origin: 'http://127.0.0.1:4173' },
        data: { message },
    });
    expect(submission.ok()).toBe(true);
    await page.goto('/login');
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL(/\/dashboard$/);
    // Other specs submit reports concurrently; scope the viewport assertion to this fixture.
    await page.goto('/dashboard?search=' + searchQuery);

    if (process.env.INBOX_EVIDENCE === 'before') {
        await page.screenshot({ path: '.tmp/inbox-first/before-desktop.png', fullPage: true });
        await page.setViewportSize({ width: 390, height: 844 });
        await page.screenshot({ path: '.tmp/inbox-first/before-mobile.png', fullPage: true });
        await page.setViewportSize({ width: 1440, height: 1000 });
    }
    const activity = page.locator('summary').filter({ hasText: /^Activity/ });
    const firstReport = page.getByRole('row').filter({ hasText: message });
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(firstReport.getByRole('link', { name: 'Open triage' })).toBeInViewport({ ratio: 1 });
    await expect(firstReport.locator('[data-slot="badge"]').filter({ hasText: /^New$/, visible: true })).toBeVisible();
    await expect(firstReport.getByRole('button', { name: 'New', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await expect(firstReport.getByRole('link', { name: 'CI widget smoke test', exact: true })).toHaveAttribute(
        'href',
        '/projects/' + process.env.E2E_PROJECT_ID,
    );
    const fits = await firstReport.evaluate((row) => {
        const container = row.closest('[data-slot=table-container]');
        return container.scrollWidth <= container.clientWidth;
    });
    expect(fits).toBe(true);
    await page.setViewportSize({ width: 320, height: 768 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await page.setViewportSize({ width: 1440, height: 1000 });
    const overview = page.getByRole('region', { name: 'Workspace overview' });
    await expect(overview).toBeHidden();
    await activity.press('Enter');
    await expect(overview.getByRole('group', { name: 'Metrics period' })).toBeVisible();
    await expect(overview.getByRole('button', { name: '30 days' })).toHaveAttribute('aria-pressed', 'true');
    const [rangeResponse] = await Promise.all([
        page.waitForResponse((res) => res.url().includes('/dashboard') && res.url().includes('days=7')),
        overview.getByRole('button', { name: '7 days' }).click(),
    ]);
    expect(rangeResponse.request().headers()['x-inertia-partial-data']).toBeUndefined();
    const rangePayload = await rangeResponse.json();
    expect(rangePayload.props.metrics?.days).toBe(7);
    await expect(page).toHaveURL(/days=7/);
    await expect(overview.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true');
    await overview.getByText('View daily counts').click();
    await expect(overview.getByRole('row')).toHaveCount(8);
    await overview.getByText('View daily counts').click();

    const status = page.locator('#dashboard-status');
    await expect(status).toHaveAccessibleName(/status/i);
    const [statusResponse] = await Promise.all([
        page.waitForResponse((res) => res.url().includes('/dashboard') && res.url().includes('status=resolved')),
        status.selectOption('resolved'),
    ]);
    expect(statusResponse.request().headers()['x-inertia-partial-data']).toContain('messages');
    expect(statusResponse.request().headers()['x-inertia-partial-data']).not.toContain('metrics');
    const statusPayload = await statusResponse.json();
    expect(statusPayload.props.metrics).toBeUndefined();
    await expect(page).toHaveURL(/status=resolved/);
    await expect(firstReport).toHaveCount(0);
    await status.selectOption('all');
    await expect(firstReport).toHaveCount(1);

    const category = page.locator('#dashboard-category');
    await expect(category).toHaveAccessibleName(/category/i);
    const [categoryResponse] = await Promise.all([
        page.waitForResponse((res) => res.url().includes('/dashboard') && res.url().includes('category=bug')),
        category.selectOption('bug'),
    ]);
    expect(categoryResponse.request().headers()['x-inertia-partial-data']).toContain('messages');
    expect(categoryResponse.request().headers()['x-inertia-partial-data']).not.toContain('metrics');
    await expect(page).toHaveURL(/category=bug/);
    await expect(firstReport).toHaveCount(0);
    await category.selectOption('all');
    await expect(firstReport).toHaveCount(1);

    await page.getByRole('searchbox').fill('No such report xyz');
    const [searchResponse] = await Promise.all([
        page.waitForResponse((res) => res.url().includes('/dashboard') && res.url().includes('search=No')),
        page.getByRole('button', { name: 'Search', exact: true }).click(),
    ]);
    expect(searchResponse.request().headers()['x-inertia-partial-data']).toContain('messages');
    expect(searchResponse.request().headers()['x-inertia-partial-data']).not.toContain('metrics');
    await expect(page).toHaveURL(/search=No/);
    await expect(overview.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true');
    await expect(overview.getByText('View daily counts')).toBeVisible();

    await page.goto('/dashboard?days=30&search=' + searchQuery);
    if (process.env.INBOX_EVIDENCE === 'after') {
        await page.screenshot({ path: '.tmp/inbox-first/after-desktop.png', fullPage: true });
    }
    await activity.click();
    await page.screenshot({ path: '.tmp/dashboard-evidence/after-desktop.png', fullPage: true });
    await activity.click();
    await page.setViewportSize({ width: 390, height: 844 });
    if (process.env.INBOX_EVIDENCE === 'after') {
        await page.screenshot({ path: '.tmp/inbox-first/after-mobile.png', fullPage: true });
    }
    await activity.click();
    await expect(overview.getByRole('button', { name: '90 days' })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const axisEnd = await overview.locator('[data-dashboard-axis] span').last().boundingBox();
    expect(axisEnd).not.toBeNull();
    expect(axisEnd.x + axisEnd.width).toBeLessThan(390);

    await page.screenshot({ path: '.tmp/dashboard-evidence/after-mobile.png', fullPage: true });
    await activity.press('Enter');
    await expect(overview).toBeHidden();
    await firstReport.getByRole('link', { name: 'Open triage' }).click();
    await expect(page).toHaveURL(/\/feedback\/\d+\?.*\bfrom=inbox\b/);
});
