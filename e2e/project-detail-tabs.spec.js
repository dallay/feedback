import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

test.use({ viewport: { width: 1440, height: 1000 } });

test('project messages are visible at entry and installation remains a deep link', async ({ page, request }) => {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    const projectPath = '/projects/' + process.env.E2E_PROJECT_ID;
    const message = 'Could the sidebar remember my last project? ' + randomUUID();
    const response = await request.post('/api/feedback/' + process.env.E2E_PROJECT_ID, {
        headers: { origin: 'http://127.0.0.1:4173' },
        data: { message },
    });
    expect(response.ok()).toBe(true);
    await page.goto('/login');
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL(/\/dashboard$/);
    await page.goto(projectPath);
    await expect(page.getByRole('heading', { name: 'Project feedback' })).toBeVisible();

    if (process.env.PROJECT_DETAIL_EVIDENCE) {
        const stage = process.env.PROJECT_DETAIL_EVIDENCE;
        await page.screenshot({ path: '.tmp/project-detail/' + stage + '-desktop.png' });
        await page.setViewportSize({ width: 390, height: 844 });
        await page.screenshot({ path: '.tmp/project-detail/' + stage + '-mobile.png' });
    }
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.getByRole('heading', { name: 'Project feedback' })).toBeInViewport({ ratio: 1 });
    await expect(page.getByRole('tab', { name: 'Feedback' })).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByText(message, { exact: true })).toBeInViewport();
    await expect(page.getByRole('heading', { name: 'Set up the feedback widget' })).toBeHidden();

    await page.setViewportSize({ width: 320, height: 768 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await page.goto('/projects');
    await page.goto(projectPath + '#project-origins');
    await expect(page.getByRole('tab', { name: 'Installation' })).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByLabel('Website origin')).toBeVisible();
    await expect(page.getByText('http://127.0.0.1:4173', { exact: true })).toHaveCount(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);

    const installation = page.getByRole('tab', { name: 'Installation' });
    await installation.focus();
    await installation.press('ArrowRight');
    const appearance = page.getByRole('tab', { name: 'Appearance' });
    await expect(appearance).toBeFocused();
    await appearance.press('Enter');
    await expect(page).toHaveURL(/[?&]tab=appearance/);
    await expect(appearance).toHaveAttribute('aria-selected', 'true');
    await page.reload();
    await expect(appearance).toHaveAttribute('aria-selected', 'true');
    await page.goBack();
    await expect(installation).toHaveAttribute('aria-selected', 'true');

    await page.evaluate(() => sessionStorage.setItem('feedback.owner-tour.pending-step', 'project-setup'));
    await page.reload();
    const popover = page.locator('.driver-popover');
    await expect(popover).toContainText('Set up the widget');
    await popover.locator('.driver-popover-next-btn').click();
    await expect(page.getByRole('tab', { name: 'Feedback' })).toHaveAttribute('aria-selected', 'true');
    await expect(popover).toBeVisible();
    await popover.locator('.driver-popover-prev-btn').click();
    await expect(installation).toHaveAttribute('aria-selected', 'true');
    await expect(popover).toContainText('Set up the widget');
});
