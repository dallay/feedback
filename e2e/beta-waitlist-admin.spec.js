import { expect, test } from './owner-auth.js';

const email = 'candidate@example.test';
const requestedAt = 1797321600;

test.use({ locale: 'en-US', timezoneId: 'UTC' });

test('beta operator can find a request and confirm the workspace before inviting', async ({ page }) => {
    test.skip(process.env.E2E_BETA_WAITLIST_ADMIN !== '1', 'A synthetic beta operator is required.');
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    let queued = false;
    let failQueuedSearch = true;
    await page.route('**/beta-waitlist/search', async (route) => {
        const { query, state } = route.request().postDataJSON();
        if (state === 'queued' && failQueuedSearch) {
            failQueuedSearch = false;
            await route.fulfill({ status: 503 });
            return;
        }
        const entryState = queued ? 'queued' : 'pending';
        const rows =
            (!state || state === entryState) && email.includes(query)
                ? [{ email, requestedAt, state: queued ? 'queued' : 'pending', workspace: null }]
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
        expect(route.request().postDataJSON()).toEqual({
            email,
            workspace: 'legacy',
            requested_at: String(requestedAt),
        });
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
    await page.screenshot({
        path: '.tmp/waitlist-admin-evidence/after-desktop.png',
        fullPage: true,
        animations: 'disabled',
    });

    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Invite', exact: true }).click();
    const confirm = page.getByRole('button', { name: 'Queue invitation' });
    await expect(confirm).toBeDisabled();
    await page.getByLabel('Destination workspace').selectOption('legacy');
    expect(requests).toBe(0);
    await confirm.click();
    await expect(page.getByText('Invitation queued.')).toBeVisible();
    expect(requests).toBe(1);
    await expect(page.getByText('No requests in this state.')).toBeVisible();
    const statuses = page.getByRole('group', { name: 'Filter requests by status' });
    const queuedFilter = statuses.getByRole('button', { name: /Queued 1/ });
    await queuedFilter.click();
    await expect(page.getByText('The waitlist is unavailable. Try again shortly.')).toBeVisible();
    await expect(statuses.getByRole('button', { name: /Pending 0/ })).toHaveAttribute('aria-pressed', 'true');
    await expect(queuedFilter).toHaveAttribute('aria-pressed', 'false');
    const queuedSearch = page.waitForRequest(
        (request) => request.url().endsWith('/beta-waitlist/search') && request.postDataJSON()?.state === 'queued',
    );
    await queuedFilter.click();
    expect((await queuedSearch).postDataJSON()).toEqual({ query: '', state: 'queued' });
    await expect(statuses.getByRole('button', { name: /Queued 1/ })).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByText(email, { exact: true }).filter({ visible: true })).toBeVisible();

    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({
        path: '.tmp/waitlist-admin-evidence/after-mobile.png',
        fullPage: true,
        animations: 'disabled',
    });
});

test('discard refresh preserves a newer search and dates follow the app language', async ({ page }) => {
    test.skip(process.env.E2E_BETA_WAITLIST_ADMIN !== '1', 'A synthetic beta operator is required.');
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    const discard = Promise.withResolvers();
    const searchStarted = Promise.withResolvers();
    const firstNewSearch = Promise.withResolvers();
    const refreshedQuery = Promise.withResolvers();
    const laterEmail = 'newer@example.test';
    let newSearchPending = false;
    await page.route('**/beta-waitlist/search', async (route) => {
        const { query } = route.request().postDataJSON();
        if (query === 'newer' && !newSearchPending) {
            newSearchPending = true;
            searchStarted.resolve();
            await firstNewSearch.promise;
        } else if (newSearchPending) {
            refreshedQuery.resolve(query);
        }
        const rows = [
            { email: query === 'newer' ? laterEmail : email, requestedAt, state: 'pending', workspace: null },
        ];
        await route.fulfill({
            json: { rows, counts: { pending: 1, inviting: 0, queued: 0, discarded: 0 }, truncated: false },
        });
    });
    await page.route('**/beta-waitlist/discard', async (route) => {
        await discard.promise;
        await route.fulfill({ status: 204 });
    });

    try {
        await page.goto('/beta-waitlist');
        const dateFormat = (locale) =>
            new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC' }).format(
                new Date(requestedAt * 1000),
            );
        await expect(page.getByRole('cell', { name: dateFormat('en'), exact: true })).toBeVisible();
        await page.getByRole('button', { name: 'Language: EN' }).click();
        await page.getByRole('menuitemradio', { name: /Español/ }).click();
        await expect(page.getByRole('cell', { name: dateFormat('es'), exact: true })).toBeVisible();
        await page.getByRole('button', { name: 'Descartar', exact: true }).click();
        await page.getByRole('button', { name: 'Confirmar descarte' }).click();

        const search = page.getByRole('searchbox');
        await search.fill('newer');
        await search.press('Enter');
        await searchStarted.promise;
        discard.resolve();
        expect(await refreshedQuery.promise).toBe('newer');
        await expect(page.getByRole('cell', { name: laterEmail, exact: true })).toBeVisible();
    } finally {
        firstNewSearch.resolve();
        discard.resolve();
    }
});
