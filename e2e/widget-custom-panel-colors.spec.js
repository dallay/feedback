import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl } from './widget-host.js';

test('applies custom widget panel colors to the category select control and options', async ({ page }) => {
    const projectName = `Themed widget ${randomUUID()}`;

    // Step 1: Create a new project and configure custom dark panel background and light text colors.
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

    // Step 2: Open the embedded widget on the host page and verify option colors match the saved palette.
    const hostPage = await page.context().newPage();
    await hostPage.goto(hostUrl(allowedOrigin, themedProjectId));
    await hostPage.getByRole('button', { name: 'Share feedback' }).click();
    const widget = hostPage.frameLocator('iframe[title="Share feedback"]');
    const categoryOption = widget.locator('#feedback-category option[value="bug"]');
    await expect(widget.locator('#feedback-category')).toBeVisible();
    const colors = await categoryOption.evaluate((element) => {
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
