import { expect, test } from './owner-auth.js';

const email = 'candidate@example.test';

test('beta operator can find a request and confirm the workspace before inviting', async ({ page }) => {
    test.skip(process.env.E2E_BETA_WAITLIST_ADMIN !== '1', 'A synthetic beta operator is required.');
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    let queued = false;
    await page.route('**/beta-waitlist/search', async (route) => {
        const { query } = route.request().postDataJSON();
        const rows = email.includes(query)
            ? [{ email, requestedAt: 1797321600, state: queued ? 'queued' : 'pending', workspace: null }]
            : [];
        await route.fulfill({
            json: {
                rows,
                counts: { pending: Number(!queued), inviting: 0, queued: Number(queued), discarded: 0 },
                truncated: false,
            },
        });
    });
    let requests = 0;
    await page.route('**/beta-waitlist/invite', async (route) => {
        expect(route.request().postDataJSON()).toEqual({ email, workspace: 'legacy' });
        requests += 1;
        queued = true;
        await route.fulfill({ status: 202 });
    });

    await page.goto('/workspaces');
    await page.getByRole('link', { name: 'Beta waitlist' }).click();
    await expect(page.getByRole('heading', { name: 'Beta waitlist' })).toBeVisible();
    await expect(page.getByText(email, { exact: true }).filter({ visible: true })).toBeVisible();

    const search = page.getByRole('searchbox');
    await search.fill('no-matching-address');
    await search.press('Enter');
    await expect(page.getByText('No requests match your search.')).toBeVisible();
    await search.fill('');
    await search.press('Enter');
    await expect(page.getByText(email, { exact: true }).filter({ visible: true })).toBeVisible();
    await page.screenshot({ path: '.tmp/waitlist-admin-evidence/after-desktop.png', fullPage: true });

    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Invite', exact: true }).click();
    const confirm = page.getByRole('button', { name: 'Queue invitation' });
    await expect(confirm).toBeDisabled();
    await page.getByLabel('Destination workspace').selectOption('legacy');
    expect(requests).toBe(0);
    await confirm.click();
    await expect(page.getByText('Invitation queued.')).toBeVisible();
    expect(requests).toBe(1);

    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({ path: '.tmp/waitlist-admin-evidence/after-mobile.png', fullPage: true });
});
