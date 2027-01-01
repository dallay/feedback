import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl } from './widget-host.js';

test('enforces high-contrast fallback and visible focus indicator under a restrictive host style reset', async ({
    page,
}) => {
    const projectName = `Low contrast widget ${randomUUID()}`;

    // Step 1: Create a project and configure intentionally low-contrast light-on-light widget colors.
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

    // Step 2: Load a host page with an aggressive *:focus reset and verify launcher contrast and focus ring.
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

    // Step 3: Open the widget and verify panel text and focus ring fallback colors enforce WCAG contrast.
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
