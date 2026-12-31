import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const projectId = process.env.E2E_PROJECT_ID;
const allowedOrigin = 'http://127.0.0.1:4173';
const disallowedOrigin = 'http://127.0.0.1:4174';

if (!projectId) {
    throw new Error('E2E_PROJECT_ID must be set by the synthetic database seed.');
}

function hostUrl(origin, widgetProjectId = projectId, options = {}) {
    const url = new URL('/', origin);
    url.searchParams.set('appUrl', appUrl);
    url.searchParams.set('projectId', widgetProjectId);
    if (options.pagePath) {
        url.searchParams.set('pagePath', options.pagePath);
    }
    if (options.routeTemplate) {
        url.searchParams.set('routeTemplate', options.routeTemplate);
    }
    if (options.appVersion) {
        url.searchParams.set('appVersion', options.appVersion);
    }
    if (options.composer) {
        url.searchParams.set('composer', options.composer);
    }
    if (options.locale) {
        url.searchParams.set('locale', options.locale);
    }
    return url.toString();
}

for (const viewport of [
    { width: 1440, height: 900 },
    { width: 390, height: 560 },
]) {
    test(`roomy composer stays keyboard reachable at ${viewport.width}px`, async ({ page }) => {
        await page.setViewportSize(viewport);
        let defaultHeight;
        for (const composer of [undefined, 'roomy']) {
            await page.goto(hostUrl(allowedOrigin, projectId, { composer }));
            await page.getByRole('button', { name: 'Share feedback' }).click();
            const widget = page.frameLocator('iframe[title="Share feedback"]');
            const textarea = widget.getByLabel('Message');
            await expect(textarea).toBeVisible();

            const minHeight = await textarea.evaluate((element) => parseFloat(getComputedStyle(element).minHeight));
            if (!composer) {
                defaultHeight = minHeight;
                continue;
            }

            expect(minHeight).toBeGreaterThan(defaultHeight);
            expect(minHeight).toBeGreaterThanOrEqual(96);
            await textarea.focus();
            await page.keyboard.type('Roomier composer, no submission.');
            await expect(textarea).toHaveValue('Roomier composer, no submission.');

            const send = widget.getByRole('button', { name: 'Send feedback' });
            for (let tab = 0; tab < 8; tab += 1) {
                await page.keyboard.press('Tab');
                if (await send.evaluate((button) => button === button.ownerDocument.activeElement)) break;
            }
            await expect(send).toBeFocused();
            await expect(send).toBeInViewport();

            await page.keyboard.press('Escape');
            await expect(page.getByRole('button', { name: 'Share feedback' })).toBeFocused();
        }
    });
}

test('allowed widget submissions reach the owner inbox and other origins are rejected', async ({ page }) => {
    const allowedMessage = `Allowed widget submission ${randomUUID()}`;
    const disallowedMessage = `Disallowed widget submission ${randomUUID()}`;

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
    await widget.getByRole('combobox').click();
    await page.keyboard.press('Escape');
    await expect(widget.getByRole('option', { name: 'Bug', exact: true })).toBeHidden();
    await expect(widget.locator('dialog')).toBeVisible();
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    const contextToggle = widget.getByRole('checkbox', { name: 'Include reproduction context' });
    await expect(contextToggle).not.toBeChecked();
    await contextToggle.check();
    await expect(widget.getByText('/account/:accountId', { exact: true })).toBeVisible();
    await expect(widget.getByText('2.4.1', { exact: true })).toBeVisible();
    await widget.getByLabel('Message').fill(allowedMessage);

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
    await expect(widget.getByRole('combobox')).toHaveText('Bug');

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

test('WebMCP fills only public fields for the authorized origin and keeps submission human', async ({ page }) => {
    const message = `WebMCP widget draft ${randomUUID()}`;
    const email = 'agent-filled@example.com';
    const submissions = [];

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

    await page.goto(hostUrl(allowedOrigin));
    // On a passive WebMCP-capable host page, the iframe mounts hidden with sandbox/allow="tools"
    // so an authorized agent can discover and fill without any prior human click.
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

    // Authorized agent can fill the form passively before any human click; submission remains human-controlled.
    const passiveResult = await widgetFrame.evaluate(
        async ({ message, email }) => {
            const registration = window.__webMcpRegistrations.find(({ tool }) => tool.name === 'fill_feedback_form');
            return registration?.tool.execute({ category: 'bug', message, email });
        },
        { message, email },
    );
    expect(passiveResult).toContain('not submitted');
    expect(submissions).toHaveLength(0);

    // Human opens the widget and sees the agent-filled draft ready for review.
    await launcher.click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.getByRole('combobox')).toHaveText('Bug');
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
    await expect(widget.getByRole('combobox')).toHaveText('Bug');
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
    await expect(widget.getByRole('combobox')).toHaveText('Feature request');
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

    // An unauthorized origin with WebMCP support still cannot frame /embed or discover/fill the tool.
    const disallowedPage = await page.context().newPage();
    await disallowedPage.addInitScript(installWebMcpStub);
    const disallowedEmbedResponse = disallowedPage.waitForResponse((response) =>
        response.url().startsWith(`${appUrl}/embed/${projectId}`),
    );
    await disallowedPage.goto(hostUrl(disallowedOrigin));
    const responseHeaders = (await disallowedEmbedResponse).headers();
    expect(responseHeaders['content-security-policy']).toContain(`frame-ancestors ${allowedOrigin}`);
    expect(responseHeaders['cache-control']).toBe('no-store');
    await disallowedPage.waitForTimeout(300);

    const disallowedRegistrations = await Promise.all(
        disallowedPage.frames().map(async (frame) => {
            try {
                return await frame.evaluate(() => window.__webMcpRegistrations?.length ?? 0);
            } catch {
                return 0;
            }
        }),
    );
    expect(disallowedRegistrations.reduce((total, count) => total + count, 0)).toBe(0);
    await disallowedPage.close();
});

test('legacy embeds can omit optional reproduction context and still submit text', async ({ page }) => {
    const message = `Text-only widget submission ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();

    const contextToggle = widget.getByRole('checkbox', { name: 'Include reproduction context' });
    await contextToggle.check();
    await expect(widget.getByText('Approximate viewport', { exact: true })).toBeVisible();
    await contextToggle.uncheck();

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

test('owner guided tour keeps its popover within a mobile viewport', async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);

    const popover = page.locator('.driver-popover');
    await expect(popover).toBeVisible();
    await page.locator('.driver-popover-next-btn').click();
    await expect(page).toHaveURL(/\/projects$/);
    await page.locator('.driver-popover-next-btn').click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    await expect(popover).toContainText('Set up the widget');
    await page.setViewportSize({ width: 390, height: 844 });
    await expect
        .poll(async () =>
            popover.evaluate((element) => {
                const { left, right } = element.getBoundingClientRect();

                return left >= 0 && right <= document.documentElement.clientWidth;
            }),
        )
        .toBe(true);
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

test('owner can create a project, install the widget, and verify first feedback', async ({ page }) => {
    const projectName = `Project setup ${randomUUID()}`;
    const feedbackMessage = `First setup feedback ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);

    await page.goto(`${appUrl}/projects`);
    await expect(page.getByRole('link', { name: 'Margindrop' })).toHaveAttribute('href', '/dashboard');
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(projectName);
    const originField = dialog.getByLabel('Website origin');
    await originField.fill(`${allowedOrigin}/store`);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(originField).toHaveAttribute('aria-invalid', 'true');
    await expect(originField).toBeFocused();
    await expect(dialog.getByLabel('Project name')).toHaveValue(projectName);

    await originField.fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const newProjectId = new URL(page.url()).pathname.split('/').at(-1);

    await expect(page.getByRole('heading', { name: 'Set up the feedback widget', level: 2 })).toBeVisible();
    await expect(page.getByRole('heading', { name: '1. Authorize your website', level: 3 })).toBeVisible();
    await expect(page.getByRole('heading', { name: '2. Install the widget', level: 3 })).toBeVisible();
    await expect(page.getByRole('heading', { name: '3. Verify the widget', level: 3 })).toBeVisible();
    await expect(page.getByText('Origin authorized', { exact: true })).toBeVisible();
    await expect(page.getByText('Not detected yet.', { exact: true })).toBeVisible();
    await expect(page.getByText('No feedback received yet.', { exact: true })).toBeVisible();
    await expect(page.locator('pre code')).toContainText(`data-project-id="${newProjectId}"`);

    await page.setViewportSize({ width: 1440, height: 900 });
    await page.screenshot({ path: 'tmp/plans/margindrop-onboarding-1440.png', fullPage: true });
    await page.setViewportSize({ width: 390, height: 844 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    await page.screenshot({ path: 'tmp/plans/margindrop-onboarding-390.png', fullPage: true });

    const websiteLink = page.getByRole('link', { name: 'Open website' });
    await expect(websiteLink).toHaveAttribute('href', allowedOrigin);
    await expect(websiteLink).toHaveAttribute('target', '_blank');
    const websitePage = await page.context().newPage();
    const presenceResponse = websitePage.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/widget-presence/${newProjectId}` &&
            response.request().method() === 'POST',
    );
    await websitePage.goto(hostUrl(allowedOrigin, newProjectId));
    expect((await presenceResponse).status()).toBe(204);
    await websitePage.waitForLoadState();

    await page.getByRole('button', { name: 'Refresh status' }).click();
    await expect(page.getByText('Last detected at')).toBeVisible();

    await websitePage.getByRole('button', { name: 'Share feedback' }).click();
    const widget = websitePage.frameLocator('iframe[title="Share feedback"]');
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Question', exact: true }).click();
    await widget.getByLabel('Message').fill(feedbackMessage);
    const submission = websitePage.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${newProjectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await submission).status()).toBe(201);

    await page.getByRole('button', { name: 'Refresh status' }).click();
    await expect(page.getByText('First feedback received.', { exact: true })).toBeVisible();
    await websitePage.close();
});

test('passive host page defers iframe and Vite chunks, applies cached config, and deduplicates presence', async ({
    page,
}) => {
    const embedRequests = [];
    const assetRequests = [];
    const presenceRequests = [];

    page.on('request', (request) => {
        const url = request.url();
        if (url.startsWith(`${appUrl}/embed/${projectId}`)) {
            embedRequests.push(url);
        }
        if (url.startsWith(`${appUrl}/build/assets/`)) {
            assetRequests.push(url);
        }
        if (url === `${appUrl}/api/widget-presence/${projectId}` && request.method() === 'POST') {
            presenceRequests.push(url);
        }
    });

    const firstPresence = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/widget-presence/${projectId}` && response.request().method() === 'POST',
    );
    await page.goto(hostUrl(allowedOrigin));
    const launcher = page.getByRole('button', { name: 'Share feedback' });
    await expect(launcher).toBeVisible();
    expect((await firstPresence).status()).toBe(204);

    // Passive page view must not mount the iframe or fetch any /embed or Vite chunk assets.
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(embedRequests).toHaveLength(0);
    expect(assetRequests).toHaveLength(0);
    expect(presenceRequests).toHaveLength(1);

    // Reloading in the same browser session must deduplicate presence pings and still defer iframe.
    await page.reload();
    await expect(launcher).toBeVisible();
    await page.waitForTimeout(300);
    await expect(page.locator('iframe')).toHaveCount(0);
    expect(embedRequests).toHaveLength(0);
    expect(assetRequests).toHaveLength(0);
    expect(presenceRequests).toHaveLength(1);

    // Dispatching margindrop:open lazily mounts the iframe and loads only the dedicated widget bundle.
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('margindrop:open')));
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await expect(widget.locator('dialog')).toBeVisible();
    expect(embedRequests).toHaveLength(1);
    expect(assetRequests.some((url) => /\/build\/assets\/widget-.*\.js$/.test(url))).toBe(true);
    expect(assetRequests.some((url) => /\/build\/assets\/widget-.*\.css$/.test(url))).toBe(true);
    expect(assetRequests.some((url) => /\/build\/assets\/app-/.test(url))).toBe(false);
});

test('launcher keyboard and focus contract works with deferred iframe and custom triggers', async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));

    const launcher = page.locator('button[aria-expanded]');
    const expectedId = `margindrop-widget-${projectId}`;
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toHaveAttribute('aria-controls', expectedId);
    await expect(page.locator('iframe')).toHaveCount(0);

    // Open via Enter on the launcher button -> lazily mounts iframe and moves focus into it.
    await launcher.focus();
    await page.keyboard.press('Enter');
    const iframe = page.locator(`iframe#${expectedId}`);
    const widget = page.frameLocator(`iframe#${expectedId}`);
    await expect(iframe).toBeVisible();
    await expect(launcher).toHaveAttribute('aria-expanded', 'true');
    await expect(iframe).toBeFocused();
    await expect(widget.locator('dialog')).toBeVisible();

    // Close via Escape -> hides iframe and restores focus to launcher.
    await widget.getByLabel('Message').focus();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Re-open via Space on launcher -> shows iframe and moves focus into it.
    await page.keyboard.press('Space');
    await expect(iframe).toBeVisible();
    await expect(launcher).toHaveAttribute('aria-expanded', 'true');
    await expect(iframe).toBeFocused();

    // Close via the widget's Close button (feedback:close postMessage) -> restores focus to launcher.
    await widget.getByRole('button', { name: 'Close' }).click();
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Open via margindrop:open with a custom connected trigger -> Escape restores focus to that custom trigger.
    await page.evaluate(() => {
        const customTrigger = document.createElement('button');
        customTrigger.id = 'custom-feedback-trigger';
        customTrigger.type = 'button';
        customTrigger.textContent = 'Custom trigger';
        document.body.appendChild(customTrigger);
        customTrigger.focus();
        window.dispatchEvent(new CustomEvent('margindrop:open', { detail: { trigger: customTrigger } }));
    });
    await expect(iframe).toBeVisible();
    await expect(launcher).toHaveAttribute('aria-expanded', 'true');
    await expect(iframe).toBeFocused();

    await widget.getByLabel('Message').focus();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(page.locator('#custom-feedback-trigger')).toBeFocused();
});

for (const localeConfig of [
    {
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
    },
    {
        locale: 'es',
        toggleName: 'Compartir comentarios',
        categoryBug: 'Error',
        contextLabel: 'Incluir contexto de reproducción',
        messageLabel: 'Mensaje',
        emailLabel: 'Correo electrónico (opcional)',
        replyConsentLabel: 'Quiero recibir una respuesta por correo electrónico.',
        sendButton: 'Enviar comentario',
        sendAnotherButton: 'Enviar otro mensaje',
        closeButton: 'Cerrar',
        successText: 'Recibimos tus comentarios.',
        initialCounter: '0 / 2.000 caracteres',
        typedCounter: '16 / 2.000 caracteres',
    },
]) {
    test(`maps structured errors, preserves inputs, counts characters, and confirms submission in ${localeConfig.locale}`, async ({
        page,
    }) => {
        const draftMessage = 'Sixteen chars!!!';
        const draftEmail = 'visitor@example.com';

        await page.goto(
            hostUrl(allowedOrigin, projectId, {
                locale: localeConfig.locale,
                routeTemplate: '/checkout',
                appVersion: '3.0.0',
            }),
        );

        const widgetToggle = page.locator('button[aria-expanded]');
        await widgetToggle.click();
        const widget = page.frameLocator(`iframe[title="${localeConfig.toggleName}"]`);

        await expect(widget.getByText(localeConfig.initialCounter, { exact: true })).toBeVisible();
        await widget.getByRole('combobox').click();
        await widget.getByRole('option', { name: localeConfig.categoryBug, exact: true }).click();
        await widget.getByRole('checkbox', { name: localeConfig.contextLabel }).check();
        await expect(widget.getByText('/checkout', { exact: true })).toBeVisible();
        await widget.getByLabel(localeConfig.messageLabel).fill(draftMessage);
        await expect(widget.getByText(localeConfig.typedCounter, { exact: true })).toBeVisible();
        await widget.getByRole('textbox', { name: localeConfig.emailLabel }).fill(draftEmail);
        await widget.getByRole('checkbox', { name: localeConfig.replyConsentLabel }).check();

        const outcomes = [
            {
                status: 429,
                body: { error: 'Too many submissions.' },
                expectedText:
                    localeConfig.locale === 'en'
                        ? 'You have reached the limit of 5 submissions per minute. Wait a minute and try again.'
                        : 'Alcanzaste el límite de 5 envíos por minuto. Espera un minuto e inténtalo de nuevo.',
            },
            {
                status: 403,
                body: { error: 'Origin not allowed.' },
                expectedText:
                    localeConfig.locale === 'en'
                        ? 'This website is not authorized to send feedback here. Contact the site owner if this keeps happening.'
                        : 'Este sitio web no está autorizado para enviar comentarios aquí. Contacta al propietario del sitio si el problema continúa.',
            },
            {
                status: 422,
                body: { errors: { reproduction_context: ['Invalid context.'] } },
                expectedText:
                    localeConfig.locale === 'en'
                        ? 'The attached reproduction context could not be accepted. Turn off reproduction context and try again.'
                        : 'No se pudo aceptar el contexto de reproducción adjunto. Desactiva el contexto de reproducción e inténtalo de nuevo.',
            },
            {
                status: 503,
                body: { message: 'Internal outage detail' },
                expectedText:
                    localeConfig.locale === 'en'
                        ? 'The feedback service is temporarily unavailable. Your message is still here. Try again in a moment.'
                        : 'El servicio de comentarios no está disponible temporalmente. Tu mensaje sigue aquí. Inténtalo de nuevo en un momento.',
            },
            {
                abort: true,
                expectedText:
                    localeConfig.locale === 'en'
                        ? 'Could not reach the feedback service. Check your connection and try again.'
                        : 'No se pudo conectar con el servicio de comentarios. Revisa tu conexión e inténtalo de nuevo.',
            },
            { status: 201, body: { message: 'Feedback received.' } },
        ];
        let step = 0;

        await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
            if (route.request().method() !== 'POST') {
                await route.continue();
                return;
            }

            const next = outcomes[step++];
            if (next?.abort) {
                await route.abort('failed');
                return;
            }

            await route.fulfill({
                status: next.status,
                contentType: 'application/json',
                headers: { 'Access-Control-Allow-Origin': allowedOrigin },
                body: JSON.stringify(next.body),
            });
        });

        for (const outcome of outcomes.slice(0, 5)) {
            await widget.getByRole('button', { name: localeConfig.sendButton }).click();
            const alert = widget.getByRole('alert');
            await expect(alert).toContainText(outcome.expectedText);

            // Inputs and toggles stay intact across every failure mode.
            await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveValue(draftMessage);
            await expect(widget.getByRole('combobox')).toHaveText(localeConfig.categoryBug);
            await expect(widget.getByRole('textbox', { name: localeConfig.emailLabel })).toHaveValue(draftEmail);
            await expect(widget.getByRole('checkbox', { name: localeConfig.replyConsentLabel })).toBeChecked();
            await expect(widget.getByRole('checkbox', { name: localeConfig.contextLabel })).toBeChecked();
        }

        // Final attempt succeeds and transitions to the confirmation view.
        await widget.getByRole('button', { name: localeConfig.sendButton }).click();
        await expect(widget.getByRole('status')).toContainText(localeConfig.successText);
        await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveCount(0);

        await widget.getByRole('button', { name: localeConfig.sendAnotherButton }).click();
        await expect(widget.getByLabel(localeConfig.messageLabel)).toBeVisible();
        await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveValue('');
        await expect(widget.getByText(localeConfig.initialCounter, { exact: true })).toBeVisible();
    });
}

test('applies custom widget panel colors to the portaled category dropdown menu', async ({ page }) => {
    const projectName = `Themed widget ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(projectName);
    await dialog.getByLabel('Website origin').fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const themedProjectId = new URL(page.url()).pathname.split('/').at(-1);

    await page.goto(`${appUrl}/projects/${themedProjectId}?tab=appearance`);
    await page.getByLabel('Panel background color').fill('#102030');
    await page.getByLabel('Panel text color').fill('#f4f6f8');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const hostPage = await page.context().newPage();
    await hostPage.goto(hostUrl(allowedOrigin, themedProjectId));
    await hostPage.getByRole('button', { name: 'Share feedback' }).click();
    const widget = hostPage.frameLocator('iframe[title="Share feedback"]');
    await widget.getByRole('combobox').click();

    const menu = widget.locator('[data-slot="select-content"]');
    await expect(menu).toBeVisible();
    const colors = await menu.evaluate((element) => {
        const style = getComputedStyle(element);
        return {
            backgroundColor: style.backgroundColor,
            color: style.color,
        };
    });
    expect(colors).toEqual({
        backgroundColor: 'rgb(16, 32, 48)',
        color: 'rgb(244, 246, 248)',
    });
    await hostPage.close();
});

test('validates first invalid control, links aria-describedby, and blocks malformed optional email before POST', async ({
    page,
}) => {
    const feedbackPosts = [];
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() !== 'POST') {
            await route.continue();
            return;
        }
        feedbackPosts.push(route.request().postDataJSON());
        await route.fulfill({
            status: 201,
            contentType: 'application/json',
            headers: { 'Access-Control-Allow-Origin': allowedOrigin },
            body: JSON.stringify({ message: 'Feedback received.' }),
        });
    });

    await page.goto(hostUrl(allowedOrigin, projectId, { locale: 'en' }));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    const category = widget.locator('#feedback-category');
    const message = widget.locator('#feedback-message');
    const email = widget.locator('#feedback-email');
    const sendButton = widget.getByRole('button', { name: 'Send feedback' });

    // Empty submit focuses the first invalid control (category) and links its FieldError via aria-describedby.
    await sendButton.click();
    await expect(category).toHaveAttribute('aria-invalid', 'true');
    await expect(category).toHaveAttribute('aria-describedby', 'feedback-category-error');
    await expect(widget.locator('#feedback-category-error')).toHaveText('Choose a valid feedback category.');
    await expect(category).toBeFocused();
    expect(feedbackPosts).toHaveLength(0);

    // Valid category + empty message focuses message and links both error and counter via aria-describedby.
    await category.click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await sendButton.click();
    await expect(message).toHaveAttribute('aria-invalid', 'true');
    await expect(message).toHaveAttribute('aria-describedby', 'feedback-message-error feedback-message-counter');
    await expect(widget.locator('#feedback-message-error')).toHaveText('Enter a message.');
    await expect(message).toBeFocused();
    expect(feedbackPosts).toHaveLength(0);

    // Nonempty malformed optional email is blocked client-side with localized error, focus, preserved fields, and zero POSTs.
    await message.fill('Reproducible issue details');
    await email.fill('  not-an-email  ');
    await sendButton.click();
    await expect(email).toHaveAttribute('aria-invalid', 'true');
    await expect(email).toHaveAttribute('aria-describedby', 'feedback-email-error');
    await expect(widget.locator('#feedback-email-error')).toHaveText('Check the email address and try again.');
    await expect(email).toBeFocused();
    await expect(category).toHaveText('Bug');
    await expect(message).toHaveValue('Reproducible issue details');
    await expect(email).toHaveValue('not-an-email');
    expect(feedbackPosts).toHaveLength(0);

    // Valid email still submits.
    await email.fill('visitor@example.com');
    await sendButton.click();
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    expect(feedbackPosts).toHaveLength(1);
    expect(feedbackPosts[0].email).toBe('visitor@example.com');

    // Omitting optional email still submits.
    await widget.getByRole('button', { name: 'Send another message' }).click();
    await category.click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await message.fill('Feedback without optional email');
    await sendButton.click();
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    expect(feedbackPosts).toHaveLength(2);
    expect(feedbackPosts[1].email).toBeUndefined();

    // Localized Spanish malformed email error blocks submission before POST and preserves fields.
    await page.goto(hostUrl(allowedOrigin, projectId, { locale: 'es' }));
    await page.getByRole('button', { name: 'Compartir comentarios' }).click();
    const esWidget = page.frameLocator('iframe[title="Compartir comentarios"]');
    const esCategory = esWidget.locator('#feedback-category');
    const esMessage = esWidget.locator('#feedback-message');
    const esEmail = esWidget.locator('#feedback-email');

    await esCategory.click();
    await esWidget.getByRole('option', { name: 'Error', exact: true }).click();
    await esMessage.fill('Detalles del problema');
    await esEmail.fill('correo-invalido');
    await esWidget.getByRole('button', { name: 'Enviar comentario' }).click();

    await expect(esEmail).toHaveAttribute('aria-invalid', 'true');
    await expect(esEmail).toHaveAttribute('aria-describedby', 'feedback-email-error');
    await expect(esWidget.locator('#feedback-email-error')).toHaveText(
        'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    );
    await expect(esEmail).toBeFocused();
    await expect(esCategory).toHaveText('Error');
    await expect(esMessage).toHaveValue('Detalles del problema');
    await expect(esEmail).toHaveValue('correo-invalido');
    expect(feedbackPosts).toHaveLength(2);
});

test('host Escape restores launcher or custom trigger focus and nested select consumes Escape first', async ({
    page,
}) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));

    const launcher = page.locator('button[data-margindrop-launcher]');
    const iframe = page.locator(`iframe#margindrop-widget-${projectId}`);
    const widget = page.frameLocator(`iframe#margindrop-widget-${projectId}`);

    await page.evaluate(() => {
        const outside = document.createElement('button');
        outside.id = 'host-outside-focus';
        outside.type = 'button';
        outside.textContent = 'Host outside button';
        document.body.appendChild(outside);

        const customTrigger = document.createElement('button');
        customTrigger.id = 'custom-host-trigger';
        customTrigger.type = 'button';
        customTrigger.textContent = 'Custom host trigger';
        document.body.appendChild(customTrigger);
    });

    await launcher.click();
    await expect(iframe).toBeVisible();
    await expect(widget.locator('#feedback-widget-title')).toBeFocused();

    // Launcher precedes iframe in DOM order so Tab moves naturally from launcher into the panel.
    const launcherBeforeIframe = await page.evaluate((id) => {
        const btn = document.querySelector('button[data-margindrop-launcher]');
        const frame = document.getElementById(id);
        return Boolean(btn && frame && btn.compareDocumentPosition(frame) & Node.DOCUMENT_POSITION_FOLLOWING);
    }, `margindrop-widget-${projectId}`);
    expect(launcherBeforeIframe).toBe(true);

    // Nested SelectContent consumes the first Escape without closing the dialog.
    await widget.getByRole('combobox').click();
    await expect(widget.getByRole('option', { name: 'Bug', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(widget.getByRole('option', { name: 'Bug', exact: true })).toBeHidden();
    await expect(widget.locator('dialog')).toBeVisible();
    await expect(iframe).toBeVisible();

    // Pressing Escape while focus is on the host page closes the widget and returns focus to the launcher.
    await page.locator('#host-outside-focus').focus();
    await expect(page.locator('#host-outside-focus')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Opening via a custom trigger and pressing Escape while focus is elsewhere on the host restores the custom trigger.
    await page.evaluate(() => {
        const trigger = document.getElementById('custom-host-trigger');
        window.dispatchEvent(new CustomEvent('margindrop:open', { detail: { trigger } }));
    });
    await expect(iframe).toBeVisible();
    await page.locator('#host-outside-focus').focus();
    await expect(page.locator('#host-outside-focus')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(page.locator('#custom-host-trigger')).toBeFocused();
});

test('enforces high-contrast fallback and visible focus indicator under a restrictive host style reset', async ({
    page,
}) => {
    const projectName = `Low contrast widget ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(projectName);
    await dialog.getByLabel('Website origin').fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const lowContrastProjectId = new URL(page.url()).pathname.split('/').at(-1);

    await page.goto(`${appUrl}/projects/${lowContrastProjectId}?tab=appearance`);
    await page.getByLabel('Button background color').fill('#ffffff');
    await page.getByLabel('Button text color').fill('#e5e5e5');
    await page.getByLabel('Panel background color').fill('#ffffff');
    await page.getByLabel('Panel text color').fill('#e5e5e5');
    await page.getByLabel('Panel accent color').fill('#e5e5e5');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const hostPage = await page.context().newPage();
    await hostPage.addInitScript(() => {
        const style = document.createElement('style');
        style.textContent = '*:focus { outline: none !important; box-shadow: none !important; }';
        document.addEventListener('DOMContentLoaded', () => document.head.appendChild(style));
    });
    await hostPage.goto(hostUrl(allowedOrigin, lowContrastProjectId));

    const launcher = hostPage.locator('button[data-margindrop-launcher]');
    await expect(launcher).toHaveCSS('background-color', 'rgb(255, 255, 255)');
    await expect(launcher).toHaveCSS('color', 'rgb(0, 0, 0)');

    // Keyboard focus on the launcher preserves a visible two-color indicator despite the host reset.
    for (let step = 0; step < 5; step += 1) {
        await hostPage.keyboard.press('Tab');
        if (await launcher.evaluate((el) => el === document.activeElement)) break;
    }
    await expect(launcher).toBeFocused();
    const focusStyle = await launcher.evaluate((el) => {
        const computed = getComputedStyle(el);
        return {
            outlineStyle: computed.outlineStyle,
            outlineWidth: computed.outlineWidth,
            boxShadow: computed.boxShadow,
        };
    });
    expect(focusStyle.outlineStyle).not.toBe('none');
    expect(focusStyle.outlineWidth).not.toBe('0px');
    expect(focusStyle.boxShadow).not.toBe('none');

    // Opening the widget enforces >= 4.5:1 panel text and >= 3:1 focus ring fallback colors.
    await hostPage.keyboard.press('Enter');
    const widget = hostPage.frameLocator('iframe[title="Share feedback"]');
    const title = widget.locator('#feedback-widget-title');
    await expect(title).toBeVisible();
    await expect(title).toHaveCSS('color', 'rgb(0, 0, 0)');
    const ringToken = await title.evaluate((el) =>
        getComputedStyle(el.ownerDocument.documentElement).getPropertyValue('--ring').trim(),
    );
    expect(ringToken).toBe('#000000');

    await hostPage.close();
});

test('enforces computed WCAG contrast when only a custom panel background color is configured', async ({ page }) => {
    const projectName = `Dark panel only ${randomUUID()}`;

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill(projectName);
    await dialog.getByLabel('Website origin').fill(allowedOrigin);
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const partialProjectId = new URL(page.url()).pathname.split('/').at(-1);

    await page.goto(`${appUrl}/projects/${partialProjectId}?tab=appearance`);
    await page.getByLabel('Panel background color').fill('#18181b');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const measurePanelContrast = async (hostPage) => {
        await hostPage.goto(hostUrl(allowedOrigin, partialProjectId));
        await hostPage.getByRole('button', { name: 'Share feedback' }).click();
        const widget = hostPage.frameLocator('iframe[title="Share feedback"]');
        const title = widget.locator('#feedback-widget-title');
        await expect(title).toBeVisible();
        await widget.getByRole('combobox').click();
        const menu = widget.locator('[data-slot="select-content"]');
        await expect(menu).toBeVisible();

        return title.evaluate((titleEl) => {
            const doc = titleEl.ownerDocument;
            const canvas = doc.createElement('canvas');
            canvas.width = 1;
            canvas.height = 1;
            const ctx = canvas.getContext('2d');
            if (!ctx) {
                throw new Error('2D canvas context unavailable');
            }

            const toRgb = (cssColor) => {
                ctx.clearRect(0, 0, 1, 1);
                ctx.fillStyle = cssColor;
                ctx.fillRect(0, 0, 1, 1);
                const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
                return [r, g, b];
            };

            const relativeLuminance = ([r, g, b]) => {
                const channel = (value) => {
                    const normalized = value / 255;
                    return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
                };
                return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
            };

            const ratio = (foreground, background) => {
                const l1 = relativeLuminance(toRgb(foreground));
                const l2 = relativeLuminance(toRgb(background));
                return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
            };

            const card = doc.querySelector('[data-slot="card"]');
            const muted = doc.getElementById('feedback-message-counter');
            const popover = doc.querySelector('[data-slot="select-content"]');
            const ringProbe = doc.createElement('span');
            ringProbe.style.color = 'var(--ring)';
            doc.body.appendChild(ringProbe);
            const ringColor = getComputedStyle(ringProbe).color;
            ringProbe.remove();

            const cardBg = getComputedStyle(card).backgroundColor;
            const popoverBg = getComputedStyle(popover).backgroundColor;

            return {
                cardBackground: cardBg,
                titleContrast: ratio(getComputedStyle(titleEl).color, cardBg),
                mutedContrast: ratio(getComputedStyle(muted).color, cardBg),
                popoverContrast: ratio(getComputedStyle(popover).color, popoverBg),
                ringContrast: ratio(ringColor, cardBg),
            };
        });
    };

    const hostPage = await page.context().newPage();
    const darkMetrics = await measurePanelContrast(hostPage);
    expect(darkMetrics.cardBackground).toBe('rgb(24, 24, 27)');
    expect(darkMetrics.titleContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.mutedContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.popoverContrast).toBeGreaterThanOrEqual(4.5);
    expect(darkMetrics.ringContrast).toBeGreaterThanOrEqual(3);

    // Light gray background alone also guards effective default --muted-foreground and --ring.
    await page.getByLabel('Panel background color').fill('#f4f4f5');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByText('Appearance saved.', { exact: true })).toBeVisible();

    const lightMetrics = await measurePanelContrast(hostPage);
    expect(lightMetrics.cardBackground).toBe('rgb(244, 244, 245)');
    expect(lightMetrics.titleContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.mutedContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.popoverContrast).toBeGreaterThanOrEqual(4.5);
    expect(lightMetrics.ringContrast).toBeGreaterThanOrEqual(3);

    await hostPage.close();
});

test('bug reports support opt-in screenshot upload, retry after failure, private triage view, and owner deletion', async ({
    page,
}) => {
    const bugMessage = `Bug with screenshot ${randomUUID()}`;
    // Valid 2x2 opaque blue PNG (synthetic fixture, no external files).
    const validPng = Buffer.from(
        'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGPgqrgDRAwQCgAjDgV51ewFyAAAAABJRU5ErkJggg==',
        'base64',
    );

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin, projectId));
    await page.getByRole('button', { name: 'Share feedback' }).click();

    const widget = page.frameLocator('iframe[title="Share feedback"]');
    const screenshotInput = widget.locator('#feedback-screenshot');

    // 1. Screenshot picker is opt-in and visible only for Bug reports.
    await expect(screenshotInput).toHaveCount(0);
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Question', exact: true }).click();
    await expect(screenshotInput).toHaveCount(0);

    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await expect(screenshotInput).toBeVisible();

    // 2. Client-side rejects unsupported SVG, then accepts valid PNG with preview.
    await screenshotInput.setInputFiles({
        name: 'evil.svg',
        mimeType: 'image/svg+xml',
        buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"></svg>'),
    });
    await expect(widget.locator('#feedback-screenshot-error')).toBeVisible();

    await screenshotInput.setInputFiles({
        name: 'checkout-bug.png',
        mimeType: 'image/png',
        buffer: validPng,
    });
    await expect(widget.locator('#feedback-screenshot-error')).toHaveCount(0);
    await expect(widget.getByAltText('Selected screenshot preview')).toBeVisible();
    await expect(widget.getByText(/checkout-bug\.png/)).toBeVisible();

    // Switching away from Bug clears the selection; re-selecting Bug starts clean.
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Question', exact: true }).click();
    await expect(screenshotInput).toHaveCount(0);
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await expect(widget.getByAltText('Selected screenshot preview')).toHaveCount(0);

    // Re-attach valid PNG and fill bug message.
    await screenshotInput.setInputFiles({
        name: 'checkout-bug.png',
        mimeType: 'image/png',
        buffer: validPng,
    });
    await widget.getByLabel('Message').fill(bugMessage);

    // 3. Simulated 503 on first multipart POST preserves form + screenshot for retry.
    let failedUploadOnce = false;
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() === 'POST' && !failedUploadOnce) {
            failedUploadOnce = true;
            await route.fulfill({
                status: 503,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'Temporary upload error' }),
            });
            return;
        }
        await route.continue();
    });

    const firstAttempt = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await firstAttempt).status()).toBe(503);
    await expect(widget.getByRole('alert')).toBeVisible();
    await expect(widget.getByAltText('Selected screenshot preview')).toBeVisible();

    // Retry succeeds with 201 Created.
    const retryAttempt = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await retryAttempt).status()).toBe(201);
    await expect(widget.getByRole('status')).toContainText('Feedback received.');

    // 4. Owner views private screenshot inline in triage with dimensions.
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }
    const row = page.getByRole('row').filter({ hasText: bugMessage });
    await row.getByRole('link', { name: 'Open triage' }).click();

    await expect(page.getByText('Screenshot', { exact: true })).toBeVisible();
    await expect(page.getByText(/image\/png/)).toBeVisible();
    await expect(page.getByText(/2 × 2 px/)).toBeVisible();
    const triageImg = page.getByAltText('Bug report screenshot attachment');
    await expect(triageImg).toBeVisible();
    const imgSrc = await triageImg.getAttribute('src');
    expect(imgSrc).toContain('/attachment');
    const naturalWidth = await triageImg.evaluate((el) => el.naturalWidth);
    expect(naturalWidth).toBe(2);

    // Unauthenticated fetch to the private attachment URL is denied (redirect to login / non-200, never image bytes).
    const anonResponse = await fetch(`${appUrl}${imgSrc}`, { redirect: 'manual' });
    expect(anonResponse.status).not.toBe(200);
    expect(anonResponse.headers.get('content-type') ?? '').not.toContain('image/');

    // 5. Real server-side owner delete retry: inject a real filesystem unlink failure on the
    // stored attachment directory, verify repeated 503 and truthful pending-deletion state across
    // reload, then restore permissions and verify retry deletes the real object while preserving feedback.
    const fs = await import('node:fs');
    const path = await import('node:path');
    const attachmentRoot = path.resolve(process.cwd(), 'storage/app/private/feedback-attachments');
    const findStoredFiles = (dir) => {
        if (!fs.existsSync(dir)) {
            return [];
        }
        const results = [];
        for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
            const fullPath = path.join(dir, entry.name);
            if (entry.isDirectory()) {
                results.push(...findStoredFiles(fullPath));
            } else if (entry.isFile()) {
                results.push(fullPath);
            }
        }
        return results;
    };

    const storedFiles = findStoredFiles(attachmentRoot);
    expect(storedFiles.length).toBeGreaterThan(0);
    const latestFile = storedFiles
        .map((filePath) => ({ filePath, mtimeMs: fs.statSync(filePath).mtimeMs }))
        .sort((left, right) => right.mtimeMs - left.mtimeMs)[0].filePath;
    const parentDir = path.dirname(latestFile);

    fs.chmodSync(parentDir, 0o555);
    try {
        // First real DELETE hits the server -> unlink fails -> server tombstones row and returns 503.
        const firstDelete = page.waitForResponse(
            (response) => response.url().endsWith(imgSrc) && response.request().method() === 'DELETE',
        );
        await page.getByRole('button', { name: 'Delete screenshot' }).click();
        expect((await firstDelete).status()).toBe(503);
        await expect(page.getByRole('alert')).toContainText('Screenshot deletion is pending');
        expect(fs.existsSync(latestFile)).toBe(true);

        // Full page reload truthfully exposes pending deletion (no broken <img>, retry button remains).
        await page.reload();
        await expect(triageImg).toHaveCount(0);
        await expect(page.getByRole('alert')).toContainText('Screenshot deletion is pending');
        await expect(page.getByRole('button', { name: 'Retry deletion' })).toBeVisible();

        // Second real DELETE while storage is still read-only MUST still return 503 (never false success).
        const secondDelete = page.waitForResponse(
            (response) => response.url().endsWith(imgSrc) && response.request().method() === 'DELETE',
        );
        await page.getByRole('button', { name: 'Retry deletion' }).click();
        expect((await secondDelete).status()).toBe(503);
        expect(fs.existsSync(latestFile)).toBe(true);
    } finally {
        fs.chmodSync(parentDir, 0o755);
    }

    // Storage recovered: retry DELETE now removes real object & DB rows and preserves parent feedback.
    await page.getByRole('button', { name: 'Retry deletion' }).click();
    await expect(
        page.getByText('Screenshot permanently deleted. The feedback report was kept.', { exact: true }),
    ).toBeVisible();
    await expect(triageImg).toHaveCount(0);
    expect(fs.existsSync(latestFile)).toBe(false);
    // Parent feedback record remains intact.
    await expect(page.getByText(bugMessage, { exact: true })).toBeVisible();
});
