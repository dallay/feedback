import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, disallowedOrigin, hostUrl, projectId } from './widget-host.js';

test('WebMCP fills only public fields for the authorized origin and keeps submission human', async ({ page }) => {
    const message = `WebMCP widget draft ${randomUUID()}`;
    const email = 'agent-filled@example.com';
    const submissions = [];

    // Step 1: Install the WebMCP stub and intercept feedback POSTs.
    const installWebMcpStub = () => {
        window.localStorage.setItem('feedback.locale', 'en');
        const registrations = [];
        Object.defineProperty(window, '__webMcpRegistrations', { configurable: true, value: registrations });
        Object.defineProperty(document, 'modelContext', {
            configurable: true,
            value: {
                async registerTool(tool, options) {
                    registrations.push({ tool, options });
                },
            },
        });
    };

    await page.addInitScript(installWebMcpStub);
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() === 'POST') {
            await route.fulfill({
                status: 201,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'Feedback received.' }),
            });
        } else {
            await route.continue();
        }
    });
    page.on('request', (request) => {
        if (request.url() === `${appUrl}/api/feedback/${projectId}` && request.method() === 'POST') {
            submissions.push(request);
        }
    });

    // Step 2: Load the authorized host page and verify passive hidden iframe mounting and tool registration.
    await page.goto(hostUrl(allowedOrigin));
    const launcher = page.getByRole('button', { name: 'Share feedback' });
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    const iframeElement = page.locator('iframe[title="Share feedback"]');
    await expect(iframeElement).toHaveCount(1);
    await expect(iframeElement).toBeHidden();
    await expect(iframeElement).toHaveAttribute('allow', 'tools');
    await expect(iframeElement).toHaveAttribute('sandbox', 'allow-forms allow-scripts allow-same-origin');

    await expect
        .poll(() => {
            const frame = page.frames().find((candidate) => candidate.url().startsWith(`${appUrl}/embed/${projectId}`));
            return frame?.evaluate(() => window.__webMcpRegistrations?.length ?? 0) ?? 0;
        })
        .toBe(1);

    const widgetFrame = page.frames().find((candidate) => candidate.url().startsWith(`${appUrl}/embed/${projectId}`));
    expect(widgetFrame).toBeDefined();
    const toolDetails = await widgetFrame.evaluate(() => {
        const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
        return registration
            ? {
                  exposedTo: registration.options.exposedTo,
                  categories: registration.tool.inputSchema.properties.category.enum,
              }
            : null;
    });
    expect(toolDetails).toEqual({
        exposedTo: [allowedOrigin],
        categories: ['bug', 'feature', 'question', 'praise'],
    });

    // Step 3: Fill the form passively via WebMCP and verify human review & submission remain required.
    const passiveResult = await widgetFrame.evaluate(
        async ({ message, email }) => {
            const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
            return registration?.tool.execute({ category: 'bug', message, email });
        },
        { message, email },
    );
    expect(passiveResult).toContain('not submitted');
    expect(submissions).toHaveLength(0);

    await launcher.click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.locator('#feedback-category')).toHaveValue('bug');
    await expect(widget.getByLabel('Message')).toHaveValue(message);
    await expect(widget.getByRole('textbox', { name: 'Email (optional)' })).toHaveValue(email);
    await expect(widget.getByRole('checkbox', { name: 'Include reproduction context' })).not.toBeChecked();
    await expect(widget.getByRole('checkbox', { name: 'I would like a reply by email.' })).not.toBeChecked();
    expect(submissions).toHaveLength(0);

    const invalidResult = await widgetFrame.evaluate(async () => {
        const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
        return registration?.tool.execute({ category: 'unsupported', message: 'Invalid category test.' });
    });
    expect(invalidResult).toContain('Invalid category');
    await expect(widget.getByText('Choose a valid feedback category.')).toBeVisible();

    const result = await widgetFrame.evaluate(
        async ({ message, email }) => {
            const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
            return registration?.tool.execute({ category: 'bug', message, email });
        },
        { message, email },
    );
    expect(result).toContain('not submitted');
    await expect(widget.locator('#feedback-category')).toHaveValue('bug');
    await expect(widget.getByLabel('Message')).toHaveValue(message);
    await expect(widget.getByRole('textbox', { name: 'Email (optional)' })).toHaveValue(email);

    const contextConsent = widget.getByRole('checkbox', { name: 'Include reproduction context' });
    await contextConsent.check();
    await expect(widget.locator('section[aria-label]')).toBeVisible();
    await widgetFrame.evaluate(
        async ({ message, email }) => {
            const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
            return registration?.tool.execute({ category: 'feature', message, email });
        },
        { message, email },
    );
    await expect(widget.locator('#feedback-category')).toHaveValue('feature');
    await expect(widget.locator('section[aria-label]')).toHaveCount(0);
    await widgetFrame.evaluate(
        async ({ message, email }) => {
            const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
            return registration?.tool.execute({ category: 'bug', message, email });
        },
        { message, email },
    );
    await expect(contextConsent).toBeChecked();
    await expect(widget.locator('section[aria-label]')).toBeVisible();
    await expect(widget.getByRole('checkbox', { name: 'I would like a reply by email.' })).not.toBeChecked();

    const submission = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);
    expect(submissions).toHaveLength(1);

    // Step 4: Verify an unauthorized origin with WebMCP support cannot frame /embed or register tools.
    const disallowedPage = await page.context().newPage();
    await disallowedPage.addInitScript(installWebMcpStub);
    const disallowedEmbedResponse = disallowedPage.waitForResponse((response) =>
        response.url().startsWith(`${appUrl}/embed/${projectId}`),
    );
    await disallowedPage.goto(hostUrl(disallowedOrigin));
    const responseHeaders = (await disallowedEmbedResponse).headers();
    expect(responseHeaders['content-security-policy']).toContain(`frame-ancestors ${allowedOrigin}`);
    expect(responseHeaders['cache-control']).toBe('no-store');

    await expect
        .poll(async () => {
            const disallowedRegistrations = await Promise.all(
                disallowedPage.frames().map(async (frame) => {
                    try {
                        return await frame.evaluate(() => window.__webMcpRegistrations?.length ?? 0);
                    } catch {
                        return 0;
                    }
                }),
            );
            return disallowedRegistrations.reduce((total, count) => total + count, 0);
        })
        .toBe(0);
    await disallowedPage.close();
});
