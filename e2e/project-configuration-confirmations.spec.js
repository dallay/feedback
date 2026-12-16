import { expect, test } from './owner-auth.js';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';

test('owner can cancel or confirm project configuration changes', async ({ page }) => {
    test.skip(!process.env.E2E_PROJECT_ID, 'Requires the synthetic owner created by ci:seed-widget.');

    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const createDialog = page.getByRole('dialog', { name: 'Create a project' });
    const projectName = `Configuration confirmations ${Date.now()}`;
    const origin = 'https://confirmation.example.test';
    await createDialog.getByLabel('Project name').fill(projectName);
    await createDialog.getByLabel('Website origin').fill(origin);
    await createDialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const projectId = new URL(page.url()).pathname.split('/').at(-1);
    await page.getByRole('tab', { name: 'Installation' }).click();

    let originDeleteRequests = 0;
    let rotateRequests = 0;
    let disableRequests = 0;
    page.on('request', (request) => {
        const pathname = new URL(request.url()).pathname;
        if (request.method() === 'DELETE' && pathname.includes(`/projects/${projectId}/origins/`)) {
            originDeleteRequests++;
        }
        if (request.method() === 'POST' && pathname.endsWith(`/projects/${projectId}/webhooks/rotate-secret`)) {
            rotateRequests++;
        }
        if (request.method() === 'DELETE' && pathname.endsWith(`/projects/${projectId}/webhooks`)) {
            disableRequests++;
        }
    });

    const originText = page.getByText(origin, { exact: true });
    await expect(originText).toBeVisible();
    await page.getByRole('button', { name: `Remove origin: ${origin}` }).click();
    const originDialog = page.getByRole('alertdialog');
    await expect(originDialog).toContainText('The feedback widget will no longer load from this origin.');
    await expect(originDialog).toContainText(origin);
    await originDialog.getByRole('button', { name: 'Cancel' }).click();
    await expect(originDialog).toBeHidden();
    await expect(originText).toBeVisible();
    expect(originDeleteRequests).toBe(0);

    await page.getByRole('button', { name: `Remove origin: ${origin}` }).click();
    const removeOriginResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'DELETE' &&
            new URL(response.url()).pathname.includes(`/projects/${projectId}/origins/`),
    );
    await originDialog.getByRole('button', { name: 'Remove origin', exact: true }).click();
    await removeOriginResponse;
    await expect(originText).toBeHidden();
    expect(originDeleteRequests).toBe(1);

    await page.getByRole('tab', { name: 'Webhooks' }).click();
    const endpoint = 'https://hooks.example.test/events';
    await page.getByLabel('HTTPS endpoint URL').fill(endpoint);
    await page.getByRole('button', { name: 'Save endpoint' }).click();

    const signingKey = page.getByText(/^whsec_[0-9a-f]{64}$/);
    await expect(signingKey).toBeVisible();
    const initialSigningKey = (await signingKey.textContent())?.trim();

    const rotateButton = page.getByRole('button', { name: 'Rotate signing key' });
    await rotateButton.click();
    const rotateDialog = page.getByRole('alertdialog');
    await expect(rotateDialog).toContainText('The current key will stop working.');
    await expect(rotateDialog).toContainText(endpoint);
    await rotateDialog.getByRole('button', { name: 'Cancel' }).click();
    expect(rotateRequests).toBe(0);
    await expect(signingKey).toHaveText(initialSigningKey);

    await rotateButton.click();
    const rotateResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' &&
            new URL(response.url()).pathname.endsWith(`/projects/${projectId}/webhooks/rotate-secret`),
    );
    await rotateDialog.getByRole('button', { name: 'Rotate signing key', exact: true }).click();
    await rotateResponse;
    expect(rotateRequests).toBe(1);
    await expect(signingKey).not.toHaveText(initialSigningKey);

    const disableButton = page.getByRole('button', { name: 'Disable endpoint' });
    await disableButton.click();
    const disableDialog = page.getByRole('alertdialog');
    await expect(disableDialog).toContainText('No new project events will be sent to this endpoint.');
    await expect(disableDialog).toContainText(endpoint);
    await disableDialog.getByRole('button', { name: 'Cancel' }).click();
    expect(disableRequests).toBe(0);
    await expect(page.getByText('Active', { exact: true })).toBeVisible();

    await disableButton.click();
    const disableResponse = page.waitForResponse(
        (response) =>
            response.request().method() === 'DELETE' &&
            new URL(response.url()).pathname.endsWith(`/projects/${projectId}/webhooks`),
    );
    await disableDialog.getByRole('button', { name: 'Disable endpoint', exact: true }).click();
    await disableResponse;
    expect(disableRequests).toBe(1);
    await expect(page.getByText('Disabled', { exact: true })).toBeVisible();
});
