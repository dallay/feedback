import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, disallowedOrigin, hostUrl, projectId } from './widget-host.js';

test('allowed widget submissions reach the owner inbox and other origins are rejected', async ({ page }) => {
    const allowedMessage = `Allowed widget submission ${randomUUID()}`;
    const disallowedMessage = `Disallowed widget submission ${randomUUID()}`;

    // Step 1: Open the allowed host page with reproduction context metadata and open the widget.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(
        hostUrl(allowedOrigin, projectId, {
            pagePath: '/account/123?token=private#settings',
            routeTemplate: '/account/:accountId',
            appVersion: '2.4.1',
        }),
    );

    const widgetToggle = page.locator('button[aria-expanded]');
    await expect(widgetToggle).toHaveAccessibleName('Share feedback');
    await expect(widgetToggle).toBeVisible();
    await widgetToggle.click();

    const widgetFrame = page.locator('iframe[title="Share feedback"]');
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widgetFrame).toBeFocused();
    await expect(widget.locator('dialog')).toBeVisible();
    await expect(widget.getByText('Share feedback', { exact: true })).toBeVisible();
    await widget.locator('#feedback-category').selectOption('bug');
    const contextToggle = widget.getByRole('checkbox', { name: 'Include reproduction context' });
    await expect(contextToggle).not.toBeChecked();
    await contextToggle.check();
    await expect(widget.getByText('/account/:accountId', { exact: true })).toBeVisible();
    await expect(widget.getByText('2.4.1', { exact: true })).toBeVisible();
    await widget.getByLabel('Message').fill(allowedMessage);

    // Step 2: Simulate a temporary 503 failure, confirm draft preservation, then retry to 201 Created.
    let simulatedFailures = 0;
    let forwardedContext;
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() === 'POST' && simulatedFailures === 0) {
            simulatedFailures += 1;
            forwardedContext = route.request().postDataJSON().reproduction_context;
            await route.fulfill({
                status: 503,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'Temporary test failure' }),
            });
            return;
        }

        await route.continue();
    });

    const failedSubmission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await failedSubmission).status()).toBe(503);
    expect(forwardedContext).toMatchObject({
        page_path: '/account/:accountId',
        app_version: '2.4.1',
        viewport: { width: 1300, height: 700 },
    });
    await expect(widget.getByRole('alert')).toBeVisible();
    await expect(widget.getByLabel('Message')).toHaveValue(allowedMessage);
    await expect(widget.locator('#feedback-category')).toHaveValue('bug');

    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    await expect(widget.getByLabel('Message')).toHaveCount(0);
    await expect(widget.getByRole('button', { name: 'Send another message' })).toBeVisible();
    await expect(widget.getByRole('button', { name: 'Close', exact: true })).toBeVisible();
    await expect(widgetToggle).toHaveAttribute('aria-expanded', 'true');

    await page.keyboard.press('Escape');
    await expect(page.locator('iframe')).toBeHidden();
    await expect(widgetToggle).toHaveAttribute('aria-expanded', 'false');
    await expect(widgetToggle).toBeFocused();

    // Step 3: Verify the submission and sanitized reproduction context in the owner inbox.
    await page.goto(`${appUrl}/dashboard`);
    await expect(page.getByText(allowedMessage, { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Close tour' }).click();
    const feedbackRow = page.getByRole('row').filter({ hasText: allowedMessage });
    await feedbackRow.getByRole('link', { name: 'Open triage' }).click();
    await expect(page.getByText('Reproduction context', { exact: true })).toBeVisible();
    await expect(page.getByText('/account/:accountId', { exact: true })).toBeVisible();
    await expect(page.getByText('2.4.1', { exact: true })).toBeVisible();
    await expect(page.getByText('token=private')).toHaveCount(0);
    await expect(page.getByText('/account/123', { exact: true })).toHaveCount(0);

    // Step 4: Verify disallowed origins are blocked by CSP frame-ancestors, CORS, and preflight.
    const disallowedPage = await page.context().newPage();
    await disallowedPage.goto(hostUrl(disallowedOrigin));
    const embedResponse = disallowedPage.waitForResponse((response) =>
        response.url().startsWith(`${appUrl}/embed/${projectId}`),
    );
    await disallowedPage.getByRole('button', { name: 'Share feedback' }).click();
    expect((await embedResponse).headers()['content-security-policy']).toContain(`frame-ancestors ${allowedOrigin}`);

    const fetchResult = await disallowedPage.evaluate(
        async ({ appUrl, projectId, message }) => {
            try {
                const response = await fetch(`${appUrl}/api/feedback/${projectId}`, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({ message, category: 'bug' }),
                });
                return { outcome: 'response', status: response.status };
            } catch {
                return { outcome: 'cors-blocked' };
            }
        },
        { appUrl, projectId, message: disallowedMessage },
    );

    expect(fetchResult).toEqual({ outcome: 'cors-blocked' });

    const rejectedPreflight = await page.request.fetch(`${appUrl}/api/feedback/${projectId}`, {
        method: 'OPTIONS',
        headers: {
            Origin: disallowedOrigin,
            'Access-Control-Request-Method': 'POST',
            'Access-Control-Request-Headers': 'content-type',
        },
    });
    expect(rejectedPreflight.status()).toBe(403);

    await page.reload();
    await expect(page.getByText(allowedMessage, { exact: true })).toBeVisible();
    await expect(page.getByText(disallowedMessage, { exact: true })).toHaveCount(0);
    await disallowedPage.close();
});
