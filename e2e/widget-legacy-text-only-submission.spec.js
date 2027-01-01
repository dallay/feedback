import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl, projectId } from './widget-host.js';

test('legacy embeds can omit optional reproduction context and still submit text', async ({ page }) => {
    const message = `Text-only widget submission ${randomUUID()}`;

    // Step 1: Open the widget, toggle reproduction context on and back off, and fill a bug message.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await widget.locator('#feedback-category').selectOption('bug');

    const contextToggle = widget.getByRole('checkbox', { name: 'Include reproduction context' });
    await contextToggle.check();
    await expect(widget.getByText('Approximate viewport', { exact: true })).toBeVisible();
    await contextToggle.uncheck();

    // Step 2: Submit and confirm the POST payload omits reproduction_context.
    await widget.getByLabel('Message').fill(message);
    const request = page.waitForRequest(
        (candidate) => candidate.url() === `${appUrl}/api/feedback/${projectId}` && candidate.method() === 'POST',
    );
    const response = page.waitForResponse(
        (candidate) =>
            candidate.url() === `${appUrl}/api/feedback/${projectId}` && candidate.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();

    expect((await response).status()).toBe(201);
    expect((await request).postDataJSON()).not.toHaveProperty('reproduction_context');
});
