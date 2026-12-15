import { mkdir } from 'node:fs/promises';
import { expect, test } from '@playwright/test';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const hostOrigin = 'http://127.0.0.1:4173';
const projectId = process.env.E2E_PROJECT_ID;
const evidencePath = '.tmp/turnstile-evidence';

test('verification runs on submit and a failed challenge keeps the draft', async ({ page }) => {
    test.skip(!process.env.WIDGET_TURNSTILE_SITE_KEY, 'Run with the synthetic Turnstile configuration.');
    expect(projectId).toBeTruthy();

    let scriptLoads = 0;
    let challengePosts = 0;
    await page.route(
        'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=margindropTurnstileReady',
        async (route) => {
            scriptLoads += 1;
            await route.fulfill({
                contentType: 'application/javascript',
                body: `
                let options;
                let attempts = 0;
                window.turnstile = {
                    render: (_container, nextOptions) => {
                        options = nextOptions;
                        return 'fixture-widget';
                    },
                    execute: () => {
                        attempts += 1;
                        if (attempts === 1) options['error-callback']();
                        else {
                            document.body.dataset.fixtureVerification = 'waiting';
                            window.addEventListener('fixture:verified', () => options.callback('browser-fixture-proof'), {
                                once: true,
                            });
                        }
                    },
                    remove: () => {},
                };
                window.margindropTurnstileReady();
            `,
            });
        },
    );
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() !== 'POST') {
            await route.continue();
            return;
        }
        challengePosts += 1;
        expect(route.request().postDataJSON()).toMatchObject({
            message: 'A short feedback draft.',
            turnstile_token: 'browser-fixture-proof',
        });
        await route.fulfill({
            status: 201,
            contentType: 'application/json',
            headers: { 'Access-Control-Allow-Origin': hostOrigin },
            body: JSON.stringify({ message: 'Feedback received.' }),
        });
    });

    const host = new URL('/', hostOrigin);
    host.searchParams.set('appUrl', appUrl);
    host.searchParams.set('projectId', projectId);
    await page.goto(host.href);
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const iframe = page.locator('iframe[title="Share feedback"]');
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    await widget.getByRole('combobox').click();
    await widget.getByRole('option', { name: 'Bug', exact: true }).click();
    await widget.getByLabel('Message').fill('A short feedback draft.');
    expect(scriptLoads).toBe(0);
    await mkdir(evidencePath, { recursive: true });
    await iframe.screenshot({ path: `${evidencePath}/01-before-submit.png` });

    await widget.getByRole('button', { name: 'Send feedback' }).click();
    await expect(widget.getByText('Your message is still here.', { exact: false })).toBeVisible();
    await expect(widget.getByLabel('Message')).toHaveValue('A short feedback draft.');
    expect(challengePosts).toBe(0);
    await iframe.screenshot({ path: `${evidencePath}/02-verification-retry.png` });

    await widget.getByRole('button', { name: 'Send feedback' }).click();
    const iframeBody = widget.locator('body');
    await expect(iframeBody).toHaveAttribute('data-fixture-verification', 'waiting');
    // Editing a draft while verification is pending must not change the in-flight submission.
    await widget.getByLabel('Message').fill('');
    await iframeBody.evaluate(() => window.dispatchEvent(new Event('fixture:verified')));
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    expect(challengePosts).toBe(1);
    expect(scriptLoads).toBe(1);
});
