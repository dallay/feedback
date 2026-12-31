import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const projectId = process.env.E2E_PROJECT_ID;
const allowedOrigin = 'http://127.0.0.1:4173';

if (!projectId) {
    throw new Error('E2E_PROJECT_ID must be set by the synthetic database seed.');
}

test.skip(!process.env.E2E_NATIVE_CHROME, 'Run pnpm run test:e2e:webmcp to use native Chrome.');

test.use({
    channel: 'chrome',
    launchOptions: { args: ['--enable-features=WebMCP'] },
});

function hostUrl() {
    const url = new URL('/', allowedOrigin);
    url.searchParams.set('appUrl', appUrl);
    url.searchParams.set('projectId', projectId);
    return url.toString();
}

test('native Chrome discovers and calls the authorized widget tool without submitting it', async ({ page }) => {
    const message = `Native WebMCP widget draft ${randomUUID()}`;
    const email = 'native-agent@example.com';
    const submissions = [];

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() === 'POST') {
            submissions.push(route.request().postDataJSON());
            await route.fulfill({
                status: 201,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'Feedback received.' }),
            });
        } else {
            await route.continue();
        }
    });

    await page.goto(hostUrl());
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.getByRole('combobox')).toBeVisible();

    const widgetFrame = page.frames().find((frame) => frame.url().startsWith(`${appUrl}/embed/${projectId}`));
    expect(widgetFrame).toBeDefined();
    await expect
        .poll(async () => (await widgetFrame.webmcp.tools()).map(({ name }) => name))
        .toEqual(['fill_feedback_form']);

    const [tool] = await widgetFrame.webmcp.tools();
    expect(tool.inputSchema.properties.category.enum).toEqual(['bug', 'feature', 'question', 'praise']);
    expect(tool.inputSchema.properties).toHaveProperty('message');
    expect(tool.inputSchema.properties).toHaveProperty('email');

    const result = await widgetFrame.webmcp.callTool('fill_feedback_form', {
        category: 'bug',
        message,
        email,
    });
    expect(result).toContain('not submitted');
    await expect(widget.locator('#feedback-category')).toHaveValue('bug');
    await expect(widget.getByLabel('Message')).toHaveValue(message);
    await expect(widget.getByRole('textbox', { name: 'Email (optional)' })).toHaveValue(email);
    await expect(widget.getByRole('checkbox', { name: 'Include reproduction context' })).not.toBeChecked();
    await expect(widget.getByRole('checkbox', { name: 'I would like a reply by email.' })).not.toBeChecked();
    expect(submissions).toHaveLength(0);

    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    await submission;

    expect(submissions).toHaveLength(1);
    expect(submissions[0]).not.toHaveProperty('reply_consent');
    expect(submissions[0]).not.toHaveProperty('reproduction_context');
});

test('native Chrome discovers private tools and keeps reply sending under human control', async ({ page }) => {
    const message = `Native WebMCP private feedback ${randomUUID()}`;
    const replyBody = `Prepared native reply ${randomUUID()}`;
    const response = await page.request.post(`${appUrl}/api/feedback/${projectId}`, {
        headers: { Origin: allowedOrigin },
        data: {
            message,
            category: 'bug',
            email: 'native-reply@example.com',
            reply_consent: true,
        },
    });
    expect(response.status()).toBe(201);

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);

    const feedbackRow = page.getByRole('row').filter({ hasText: message });
    await expect(feedbackRow).toBeVisible();
    const feedbackHref = await feedbackRow.getByRole('link', { name: 'Open triage' }).getAttribute('href');
    expect(feedbackHref).toBeTruthy();
    await page.goto(new URL(feedbackHref, appUrl).toString());

    const expectedToolNames = [
        'get_open_feedback',
        'set_feedback_status',
        'add_internal_note',
        'set_issue_link',
        'link_duplicate',
        'unlink_duplicate',
        'prepare_reply',
    ].sort();
    await expect
        .poll(async () => (await page.webmcp.tools()).map(({ name }) => name).sort())
        .toEqual(expectedToolNames);

    const snapshot = await page.webmcp.callTool('get_open_feedback', {});
    expect(JSON.stringify(snapshot)).toContain(message);

    const statusResult = await page.webmcp.callTool('set_feedback_status', { status: 'in progress' });
    expect(JSON.stringify(statusResult)).toContain('success');
    await expect(page.getByRole('button', { name: 'In progress', exact: true })).toHaveAttribute(
        'aria-pressed',
        'true',
    );

    const replyRequests = [];
    const replyPath = new URL(feedbackHref, appUrl).pathname + '/replies';
    page.on('request', (request) => {
        if (new URL(request.url()).pathname === replyPath) {
            replyRequests.push(request);
        }
    });

    const replyResult = await page.webmcp.callTool('prepare_reply', { body: replyBody });
    expect(JSON.stringify(replyResult)).toContain('preview');
    await expect(page.locator('#feedback-reply-preview-title')).toBeVisible();
    await expect(page.getByText(replyBody, { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Send reply' })).toBeVisible();
    expect(replyRequests).toHaveLength(0);
});
