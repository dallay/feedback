import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl, projectId } from './widget-host.js';

test('owner triage does not offer a reply shortcut for an address without consent', async ({ page }) => {
    const message = `Email without reply consent ${randomUUID()}`;
    const email = 'no-consent@example.com';

    // Step 1: Submit feedback with an optional email address while leaving reply consent unchecked.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.getByRole('checkbox', { name: 'I would like a reply by email.' })).not.toBeChecked();
    await widget.locator('#feedback-category').selectOption('bug');
    await widget.getByLabel('Message').fill(message);
    await widget.getByRole('textbox', { name: 'Email (optional)' }).fill(email);
    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);

    // Step 2: Open owner triage and verify no reply shortcut or preview reply action is offered.
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    await expect(closeTour).toBeVisible();
    await closeTour.click();

    const feedbackRow = page.getByRole('row').filter({ hasText: message });
    await expect(feedbackRow).toBeVisible();
    await expect(feedbackRow.getByRole('link', { name: 'Reply by email' })).toHaveCount(0);
    await feedbackRow.getByRole('link', { name: 'Open triage' }).click();
    await expect(page.getByRole('textbox', { name: 'Private note' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'GitHub or Linear issue URL' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Preview reply' })).toHaveCount(0);
});
