import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const projectId = process.env.E2E_PROJECT_ID;
const allowedOrigin = 'http://127.0.0.1:4173';
const disallowedOrigin = 'http://127.0.0.1:4174';

if (!projectId) {
    throw new Error('E2E_PROJECT_ID must be set by the synthetic database seed.');
}

function hostUrl(origin) {
    const url = new URL('/', origin);
    url.searchParams.set('appUrl', appUrl);
    url.searchParams.set('projectId', projectId);
    return url.toString();
}

test('allowed widget submissions reach the owner inbox and other origins are rejected', async ({ page }) => {
    const allowedMessage = `Allowed widget submission ${randomUUID()}`;
    const disallowedMessage = `Disallowed widget submission ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));

    const openWidget = page.getByRole('button', { name: 'Share feedback' });
    await expect(openWidget).toBeVisible();
    await openWidget.click();

    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.getByText('Share feedback', { exact: true })).toBeVisible();
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await widget.getByLabel('Message').fill(allowedMessage);

    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);
    await expect(page.getByRole('button', { name: 'Share feedback' })).toHaveAttribute('aria-expanded', 'false');

    await page.goto(`${appUrl}/login`);
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    await expect(page).toHaveURL(`${appUrl}/dashboard`);
    await expect(page.getByText(allowedMessage, { exact: true })).toBeVisible();

    const disallowedPage = await page.context().newPage();
    const embedResponse = disallowedPage.waitForResponse((response) =>
        response.url().startsWith(`${appUrl}/embed/${projectId}`),
    );
    await disallowedPage.goto(hostUrl(disallowedOrigin));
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

test('owner triage does not offer a reply shortcut for an address without consent', async ({ page }) => {
    const message = `Email without reply consent ${randomUUID()}`;
    const email = 'no-consent@example.com';

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.getByRole('checkbox', { name: 'I would like a reply by email.' })).not.toBeChecked();
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await widget.getByLabel('Message').fill(message);
    await widget.getByRole('textbox', { name: 'Email (optional)' }).fill(email);
    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);

    await page.goto(`${appUrl}/login`);
    await page.getByLabel('Email').fill('ci-owner@example.com');
    await page.getByLabel('Password').fill('ci-e2e-password');
    await page.getByRole('button', { name: 'Sign in' }).click();
    const card = page.locator('[data-slot="card"]').filter({ hasText: message });
    await expect(card).toBeVisible();
    await expect(card.getByRole('link', { name: 'Reply by email' })).toHaveCount(0);
    await card.getByRole('link', { name: 'Open triage' }).click();
    await expect(page.getByRole('textbox', { name: 'Private note' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'GitHub or Linear issue URL' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Preview reply' })).toHaveCount(0);
});
