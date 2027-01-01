import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl } from './widget-host.js';

test('owner can create a project, install the widget, and verify first feedback', async ({ page }) => {
    const projectName = `Project setup ${randomUUID()}`;
    const feedbackMessage = `First setup feedback ${randomUUID()}`;

    // Step 1: Create a new project, confirming invalid origin validation before submitting a valid origin.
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

    // Step 2: Verify the installation checklist and responsive layout on desktop and mobile.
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

    // Step 3: Load the host site to trigger widget presence, then submit first feedback and refresh status.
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
    await widget.locator('#feedback-category').selectOption('question');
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
