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

test('duplicate picker combobox supports keyboard, pointer, and touch selection, ARIA ownership, async loading safety, and persistence', async ({
    browser,
    ownerStorageState,
    page,
    request,
}) => {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    const origin = 'http://127.0.0.1:4173';
    const runId = randomUUID();

    // Create an isolated project so submitting three fixture reports does not
    // consume the shared E2E_PROJECT_ID 5/minute per-project rate-limit bucket.
    await page.goto('/projects');
    await page.getByRole('button', { name: 'New project' }).click();
    const createDialog = page.getByRole('dialog', { name: 'Create a project' });
    await createDialog.getByLabel('Project name').fill('Duplicate picker a11y ' + runId);
    await createDialog.getByLabel('Website origin').fill(origin);
    await createDialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);

    const projectPath = new URL(page.url()).pathname;
    const projectId = projectPath.split('/').at(-1);
    const canonicalMessage = 'Canonical report for duplicate picker a11y ' + runId;
    const firstCandidateMessage = 'First duplicate candidate report ' + runId;
    const secondCandidateMessage = 'Second duplicate candidate report ' + runId;

    for (const message of [canonicalMessage, firstCandidateMessage, secondCandidateMessage]) {
        const submission = await request.post('/api/feedback/' + projectId, {
            headers: { origin },
            data: { message, category: 'bug' },
        });
        expect(submission.status()).toBe(201);
    }

    const filter = new URLSearchParams({ search: canonicalMessage });
    await page.goto(projectPath + '?' + filter);
    await page.getByRole('link', { name: /Open triage/ }).click();
    await expect(page.getByRole('heading', { name: 'Feedback triage', exact: true })).toBeVisible();

    const combobox = page.getByRole('combobox', { name: 'Find a report to link' });
    const listbox = page.getByRole('listbox', { name: 'Find a report to link' });
    const statusRegion = combobox.locator('xpath=ancestor::div[2]').getByRole('status');

    // Move pointer away from the dropdown region so mouseenter does not alter keyboard active index.
    await page.mouse.move(0, 0);

    // Closed state: no dangling aria-controls or aria-activedescendant.
    await expect(combobox).toHaveAttribute('id', 'related-feedback-id');
    await expect(combobox).toHaveAttribute('aria-expanded', 'false');
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);
    await expect(statusRegion).toHaveAttribute('aria-live', 'polite');
    await expect(statusRegion).toHaveAttribute('aria-atomic', 'true');
    await expect(statusRegion).toHaveText('');

    // Open picker via focus and filter to our two candidate reports.
    await combobox.focus();
    await expect(combobox).toHaveAttribute('aria-expanded', 'true');
    const filteredResponse = page.waitForResponse(
        (response) =>
            response.url().includes('/duplicates/candidates') &&
            response.url().includes(encodeURIComponent(runId)) &&
            response.status() === 200,
    );
    await combobox.fill(runId);
    await filteredResponse;
    await expect(listbox).toBeVisible();
    await expect(listbox).toHaveAttribute('id', 'duplicate-candidate-listbox');
    await expect(combobox).toHaveAttribute('aria-controls', 'duplicate-candidate-listbox');

    const options = listbox.getByRole('option');
    await expect(options).toHaveCount(2);
    // Listbox owns only direct role="option" children and no nested focusable buttons.
    expect(await listbox.locator(':scope > :not([role="option"])').count()).toBe(0);
    await expect(listbox.locator('[role="option"] button')).toHaveCount(0);

    const firstOptionId = await options.nth(0).getAttribute('id');
    const secondOptionId = await options.nth(1).getAttribute('id');
    expect(firstOptionId).toMatch(/^duplicate-candidate-option-\d+$/);
    expect(secondOptionId).toMatch(/^duplicate-candidate-option-\d+$/);
    await expect(combobox).toHaveAttribute('aria-activedescendant', firstOptionId ?? '');

    if (process.env.DUPLICATE_PICKER_EVIDENCE) {
        await combobox.scrollIntoViewIfNeeded();
        await page.screenshot({ path: process.env.DUPLICATE_PICKER_EVIDENCE + '-open.png' });
    }

    // ArrowDown and ArrowUp move aria-activedescendant while keeping focus on the input.
    await combobox.press('ArrowDown');
    await expect(combobox).toBeFocused();
    await expect(combobox).toHaveAttribute('aria-activedescendant', secondOptionId ?? '');
    await combobox.press('ArrowUp');
    await expect(combobox).toBeFocused();
    await expect(combobox).toHaveAttribute('aria-activedescendant', firstOptionId ?? '');

    // Escape closes the picker and clears aria-controls and aria-activedescendant.
    await combobox.press('Escape');
    await expect(listbox).toBeHidden();
    await expect(combobox).toHaveAttribute('aria-expanded', 'false');
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);
    await expect(combobox).toBeFocused();

    // ArrowUp while closed opens the picker safely with a valid active descendant.
    await combobox.press('ArrowUp');
    await expect(listbox).toBeVisible();
    await expect(combobox).toHaveAttribute('aria-activedescendant', firstOptionId ?? '');

    // Tab closes the picker, resets active descendant, and moves focus naturally.
    await combobox.press('Tab');
    await expect(listbox).toBeHidden();
    await expect(combobox).toHaveAttribute('aria-expanded', 'false');
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);
    await expect(combobox).not.toBeFocused();

    // Re-open, select active option with Enter, and verify selection summary.
    await combobox.focus();
    await expect(listbox).toBeVisible();
    await combobox.press('Enter');
    await expect(listbox).toBeHidden();
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);

    const clearButton = page.getByRole('button', { name: 'Clear selected report' });
    await expect(clearButton).toBeVisible();

    if (process.env.DUPLICATE_PICKER_EVIDENCE) {
        await page.screenshot({ path: process.env.DUPLICATE_PICKER_EVIDENCE + '-selected.png' });
    }

    // Clearing selection restores focus to #related-feedback-id and fetches candidates once.
    let clearFetchCount = 0;
    const countCandidateRequests = (req) => {
        if (req.url().includes('/duplicates/candidates')) {
            clearFetchCount += 1;
        }
    };
    page.on('request', countCandidateRequests);
    const clearCandidatesResponse = page.waitForResponse(
        (response) => response.url().includes('/duplicates/candidates') && response.status() === 200,
    );
    await clearButton.focus();
    await page.keyboard.press('Enter');
    await clearCandidatesResponse;
    await expect(combobox).toBeFocused();
    await expect(listbox).toBeVisible();
    page.off('request', countCandidateRequests);
    expect(clearFetchCount).toBe(1);

    // Empty-result state announces via persistent polite status region without dangling ARIA refs.
    await combobox.fill('no-matching-candidate-' + randomUUID());
    await expect(statusRegion).toHaveText('No eligible reports match your search.');
    await expect(listbox).toBeHidden();
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);

    // Error state announces via role="alert" without dangling ARIA refs.
    await page.route('**/duplicates/candidates*', (route) =>
        route.fulfill({
            status: 500,
            contentType: 'application/json',
            body: JSON.stringify({ error: 'search failed' }),
        }),
    );
    await combobox.fill('trigger-search-error-' + randomUUID());
    await expect(
        page.getByRole('alert').filter({ hasText: 'Could not load candidate reports. Try again.' }),
    ).toBeVisible();
    await expect(listbox).toBeHidden();
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);
    await page.unroute('**/duplicates/candidates*');

    // Reload both candidates so prior results exist, then verify no stale selection while async search is loading.
    const reloadCandidatesResponse = page.waitForResponse(
        (response) =>
            response.url().includes('/duplicates/candidates') &&
            response.url().includes(encodeURIComponent(runId)) &&
            response.status() === 200,
    );
    await combobox.fill(runId);
    await reloadCandidatesResponse;
    await expect(options).toHaveCount(2);

    let markSearchRequested;
    const searchRequested = new Promise((resolve) => {
        markSearchRequested = resolve;
    });
    let releaseSearch;
    const searchReleased = new Promise((resolve) => {
        releaseSearch = resolve;
    });

    await page.route('**/duplicates/candidates*', async (route) => {
        markSearchRequested();
        await searchReleased;
        await route.continue();
    });

    const linkButton = page.getByRole('button', { name: 'Link report', exact: true });
    await combobox.fill(firstCandidateMessage);
    await expect(statusRegion).toHaveText('Searching eligible reports…');
    await expect(listbox).toBeHidden();
    await expect(combobox).not.toHaveAttribute('aria-controls', /.+/);
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);

    await searchRequested;
    await combobox.press('ArrowDown');
    await combobox.press('Enter');
    await expect(clearButton).toBeHidden();
    await expect(linkButton).toBeDisabled();
    await expect(combobox).toHaveValue(firstCandidateMessage);
    await expect(listbox).toBeHidden();
    await expect(combobox).not.toHaveAttribute('aria-activedescendant', /.+/);

    const firstCandidateResponse = page.waitForResponse(
        (response) =>
            response.url().includes('/duplicates/candidates') &&
            response.url().includes(encodeURIComponent(firstCandidateMessage)) &&
            response.status() === 200,
    );
    releaseSearch();
    await firstCandidateResponse;
    await page.unroute('**/duplicates/candidates*');

    // Pointer click selects the candidate and persists the duplicate link across a full reload.
    const firstOption = listbox.getByRole('option').filter({ hasText: firstCandidateMessage });
    await expect(firstOption).toBeVisible();
    await firstOption.click();
    await expect(listbox).toBeHidden();
    await expect(clearButton).toBeVisible();
    await expect(linkButton).toBeEnabled();

    await linkButton.click();
    await expect(page.locator('ol li').filter({ hasText: firstCandidateMessage })).toBeVisible();
    await expect(clearButton).toBeHidden();
    await expect(linkButton).toBeDisabled();
    await expect(combobox).toHaveValue('');

    await page.reload();
    await expect(page.locator('ol li').filter({ hasText: firstCandidateMessage })).toBeVisible();

    // Touch tap selects a candidate on a touch viewport and persists the duplicate link across reload.
    const triageUrl = page.url();
    const touchContext = await browser.newContext({
        hasTouch: true,
        storageState: ownerStorageState,
        viewport: { width: 390, height: 844 },
    });

    try {
        const touchPage = await touchContext.newPage();
        await touchPage.addInitScript(() => {
            localStorage.setItem('feedback.locale', 'en');
            localStorage.setItem('feedback.owner-tour.auto-started', '1');
        });

        await touchPage.goto(triageUrl);
        await touchPage.locator('summary').filter({ hasText: 'Related reports' }).tap();

        const touchCombobox = touchPage.getByRole('combobox', { name: 'Find a report to link' });
        const touchListbox = touchPage.getByRole('listbox', { name: 'Find a report to link' });
        const touchLinkButton = touchPage.getByRole('button', { name: 'Link report', exact: true });
        const touchClearButton = touchPage.getByRole('button', { name: 'Clear selected report' });

        await touchCombobox.tap();
        const secondCandidateResponse = touchPage.waitForResponse(
            (response) =>
                response.url().includes('/duplicates/candidates') &&
                response.url().includes(encodeURIComponent(secondCandidateMessage)) &&
                response.status() === 200,
        );
        await touchCombobox.fill(secondCandidateMessage);
        await secondCandidateResponse;

        const secondOption = touchListbox.getByRole('option').filter({ hasText: secondCandidateMessage });
        await expect(secondOption).toBeVisible();
        await secondOption.tap();
        await expect(touchListbox).toBeHidden();
        await expect(touchClearButton).toBeVisible();
        await expect(touchLinkButton).toBeEnabled();

        await touchLinkButton.tap();
        await expect(touchPage.locator('ol li').filter({ hasText: secondCandidateMessage })).toBeVisible();
        await expect(touchClearButton).toBeHidden();
        await expect(touchLinkButton).toBeDisabled();

        await touchPage.reload();
        await touchPage.locator('summary').filter({ hasText: 'Related reports' }).tap();
        await expect(touchPage.locator('ol li').filter({ hasText: firstCandidateMessage })).toBeVisible();
        await expect(touchPage.locator('ol li').filter({ hasText: secondCandidateMessage })).toBeVisible();
    } finally {
        await touchContext.close();
    }
});
