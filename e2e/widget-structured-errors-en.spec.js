import { expect, test } from './owner-auth.js';
import { assertLocalizedWidgetErrorMapping } from './widget-host.js';

test('maps structured errors, preserves inputs, counts characters, and confirms submission in en', async ({ page }) => {
    // Step 1: Verify English structured error mapping, draft preservation, live counter, and confirmation reset.
    const widget = await assertLocalizedWidgetErrorMapping(page, {
        locale: 'en',
        toggleName: 'Share feedback',
        categoryBug: 'Bug',
        contextLabel: 'Include reproduction context',
        messageLabel: 'Message',
        emailLabel: 'Email (optional)',
        replyConsentLabel: 'I would like a reply by email.',
        sendButton: 'Send feedback',
        sendAnotherButton: 'Send another message',
        closeButton: 'Close',
        successText: 'Feedback received.',
        initialCounter: '0 / 2,000 characters',
        typedCounter: '16 / 2,000 characters',
    });
    await expect(widget.getByLabel('Message')).toHaveValue('');
    await expect(widget.getByText('0 / 2,000 characters', { exact: true })).toBeVisible();
});
