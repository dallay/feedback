import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const allowedOrigin = 'http://127.0.0.1:4173';

async function callWebMcpTool(page, name, input = {}) {
    return page.evaluate(
        async ({ name, input }) => {
            const registration = window.__webMcpRegistrations?.find(({ tool }) => tool.name === name);
            if (!registration) {
                throw new Error(`WebMCP tool ${name} is not registered.`);
            }

            return registration.tool.execute(input);
        },
        { name, input },
    );
}

test('private WebMCP manages only the open feedback and leaves reply sending under human control', async ({
    page,
    browser,
}) => {
    const message = `Private WebMCP feedback ${randomUUID()}`;
    const email = 'reply-consent@example.com';
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }

    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(`WebMCP private ${randomUUID()}`);
    await dialog.getByLabel('Website origin').fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const projectId = new URL(page.url()).pathname.split('/').at(-1);
    expect(projectId).toBeTruthy();

    const createFeedback = async (feedbackMessage, feedbackEmail, replyConsent) => {
        const response = await page.request.post(`${appUrl}/api/feedback/${projectId}`, {
            headers: { Origin: allowedOrigin },
            data: {
                message: feedbackMessage,
                category: 'bug',
                email: feedbackEmail,
                reply_consent: replyConsent,
            },
        });
        expect(response.status()).toBe(201);
    };

    await createFeedback(message, email, true);
    await page.addInitScript(() => {
        const registrations = [];
        Object.defineProperty(window, '__webMcpRegistrations', { configurable: true, value: registrations });
        Object.defineProperty(document, 'modelContext', {
            configurable: true,
            value: {
                async registerTool(tool, options) {
                    const registration = { tool, options };
                    registrations.push(registration);
                    options.signal?.addEventListener(
                        'abort',
                        () => registrations.splice(registrations.indexOf(registration), 1),
                        { once: true },
                    );
                },
            },
        });
    });
    await page.goto(`${appUrl}/dashboard`);
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }

    const feedbackRow = page.getByRole('row').filter({ hasText: message });
    await expect(feedbackRow).toBeVisible();
    const feedbackHref = await feedbackRow.getByRole('link', { name: 'Open triage' }).getAttribute('href');
    expect(feedbackHref).toBeTruthy();

    const relatedMessage = `Private WebMCP related feedback ${randomUUID()}`;
    await createFeedback(relatedMessage, '', false);
    await page.goto(new URL(page.url()).pathname);
    const relatedRow = page.getByRole('row').filter({ hasText: relatedMessage });
    await expect(relatedRow).toBeVisible();
    const relatedHref = await relatedRow.getByRole('link', { name: 'Open triage' }).getAttribute('href');
    const relatedId = Number(new URL(relatedHref, appUrl).pathname.split('/').at(-1));
    expect(relatedId).toBeGreaterThan(0);

    const anonymousContext = await browser.newContext({ storageState: { cookies: [], origins: [] } });
    const anonymousPage = await anonymousContext.newPage();
    await anonymousPage.goto(new URL(feedbackHref, appUrl).toString());
    await expect(anonymousPage).toHaveURL(`${appUrl}/login`);
    await anonymousContext.close();

    await page.goto(new URL(feedbackHref, appUrl).toString());
    await expect.poll(() => page.evaluate(() => window.__webMcpRegistrations?.length ?? 0)).toBe(7);
    const tools = await page.evaluate(() =>
        window.__webMcpRegistrations.map(({ tool, options }) => ({
            name: tool.name,
            annotations: tool.annotations,
            exposedTo: options.exposedTo ?? null,
        })),
    );
    expect(tools.map(({ name }) => name)).toEqual([
        'get_open_feedback',
        'set_feedback_status',
        'add_internal_note',
        'set_issue_link',
        'link_duplicate',
        'unlink_duplicate',
        'prepare_reply',
    ]);
    expect(tools.find(({ name }) => name === 'get_open_feedback')).toMatchObject({
        annotations: { readOnlyHint: true, untrustedContentHint: true },
        exposedTo: null,
    });

    const snapshot = await page.evaluate(async () => {
        const tool = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'get_open_feedback')?.tool;
        return tool?.execute({});
    });
    expect(snapshot).toContain(message);
    expect(snapshot).not.toContain(relatedMessage);

    const invalidStatus = await callWebMcpTool(page, 'set_feedback_status', { status: 'deleted' });
    expect(invalidStatus).toContain('Invalid status');
    await expect(page.getByRole('button', { name: 'New', exact: true })).toHaveAttribute('aria-pressed', 'true');
    const statusResult = await callWebMcpTool(page, 'set_feedback_status', { status: 'in progress' });
    expect(statusResult).toContain('success');
    await expect(page.getByRole('button', { name: 'In progress', exact: true })).toHaveAttribute(
        'aria-pressed',
        'true',
    );

    const note = `Private note ${randomUUID()}`;
    const noteResult = await callWebMcpTool(page, 'add_internal_note', { body: note });
    expect(noteResult).toContain('success');
    await expect(page.getByText(note, { exact: true })).toBeVisible();

    const issueUrl = 'https://github.com/acme/feedback/issues/42';
    const invalidIssueUrl = 'https://github.com/acme/feedback';
    const invalidIssueLinkResult = await callWebMcpTool(page, 'set_issue_link', { url: invalidIssueUrl });
    expect(invalidIssueLinkResult).toContain('rejected by validation');
    await expect(page.getByRole('alert')).toContainText('Enter a valid HTTPS GitHub or Linear issue URL.');
    const issueLinkResult = await callWebMcpTool(page, 'set_issue_link', { url: issueUrl });
    expect(issueLinkResult).toContain('success');
    await expect(page.getByRole('link', { name: issueUrl })).toBeVisible();

    const linkResult = await callWebMcpTool(page, 'link_duplicate', { related_feedback_id: relatedId });
    expect(linkResult).toContain('success');
    await expect(page.getByRole('link', { name: `Report #${relatedId}` })).toBeVisible();
    const unlinkResult = await callWebMcpTool(page, 'unlink_duplicate', { related_feedback_id: relatedId });
    expect(unlinkResult).toContain('success');
    await expect(page.getByRole('link', { name: `Report #${relatedId}` })).toHaveCount(0);

    const replyRequests = [];
    const feedbackId = new URL(feedbackHref, appUrl).pathname.split('/').at(-1);
    page.on('request', (request) => {
        if (request.url().endsWith(`/projects/${projectId}/feedback/${feedbackId}/replies`)) {
            replyRequests.push(request);
        }
    });
    const replyBody = `Prepared reply ${randomUUID()}`;
    const replyResult = await callWebMcpTool(page, 'prepare_reply', { body: replyBody });
    expect(replyResult).toContain('preview');
    await expect(page.locator('#feedback-reply-preview-title')).toBeVisible();
    await expect(page.getByText(replyBody, { exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Send reply' })).toBeVisible();
    expect(replyRequests).toHaveLength(0);
});
