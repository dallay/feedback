import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';

test.use({ viewport: { width: 1440, height: 1000 } });

test('triage keeps the reply close to the report and returns to a filtered inbox', async ({ page, request }) => {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    const message = 'Opening the export screen shows a blank page. ' + randomUUID();
    const origin = 'http://127.0.0.1:4173';
    const projectPath = '/projects/' + process.env.E2E_PROJECT_ID;
    const submission = await request.post('/api/feedback/' + process.env.E2E_PROJECT_ID, {
        headers: { origin },
        data: {
            message,
            category: 'bug',
            email: 'visitor@example.test',
            reply_consent: true,
            reproduction_context: {
                page_path: '/exports',
                app_version: '1.2.3',
                viewport: { width: 400, height: 800 },
            },
        },
    });
    expect(submission.status()).toBe(201);

    const filter = new URLSearchParams({ status: 'new', category: 'bug', search: message });
    await page.goto(projectPath + '?' + filter);
    await page.getByRole('link', { name: /Open triage/ }).click();
    await expect(page.getByRole('heading', { name: 'Feedback triage', exact: true })).toBeVisible();
    await expect(page.getByText(message, { exact: true })).toBeVisible();

    if (process.env.TRIAGE_EVIDENCE) {
        const stage = process.env.TRIAGE_EVIDENCE;
        await page.screenshot({ path: '.tmp/triage/' + stage + '-desktop.png' });
        await page.setViewportSize({ width: 390, height: 844 });
        await page.screenshot({ path: '.tmp/triage/' + stage + '-mobile.png' });
    }
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.getByLabel('Your reply')).toBeInViewport();
    await expect(page.getByRole('button', { name: 'Send reply', exact: true })).toHaveCount(0);
    const reply = 'Could you check whether the export finishes after refreshing?';
    await page.getByLabel('Your reply').fill(reply);
    await page.getByRole('button', { name: 'Preview reply' }).click();
    await expect(page.getByText(reply, { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Send reply', exact: true })).toBeVisible();

    await expect(page.getByText('/exports', { exact: true })).toBeHidden();
    await page.locator('summary').filter({ hasText: 'Reproduction context' }).click();
    await expect(page.getByText('/exports', { exact: true })).toBeVisible();
    await page.setViewportSize({ width: 320, height: 768 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);

    const note = 'Verified in the test workspace.';
    await page.getByRole('textbox', { name: 'Private note' }).fill(note);
    await page.getByRole('button', { name: 'Add note' }).click();
    await expect(page.getByText(note, { exact: true })).toBeVisible();
    await page.getByRole('link', { name: 'Back to project inbox' }).click();
    await expect(page).toHaveURL((url) => url.pathname === projectPath);
    await expect(page.getByRole('searchbox')).toHaveValue(message);
    const returned = new URL(page.url()).searchParams;
    expect(returned.get('status')).toBe('new');
    expect(returned.get('category')).toBe('bug');

    await page.goto('/dashboard?days=7&' + filter);
    await page.getByRole('link', { name: /Open triage/ }).click();
    await page.getByRole('link', { name: 'Back to inbox', exact: true }).click();
    await expect(page).toHaveURL((url) => url.pathname === '/dashboard');
    expect(new URL(page.url()).searchParams.get('days')).toBe('7');
    await expect(page.getByRole('searchbox')).toHaveValue(message);
});
