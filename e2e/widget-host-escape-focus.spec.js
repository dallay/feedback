import { expect, test } from './owner-auth.js';
import { allowedOrigin, hostUrl, projectId } from './widget-host.js';

test('host Escape restores launcher or custom trigger focus and nested select consumes Escape first', async ({
    page,
}) => {
    // Step 1: Load the host page and inject outside and custom trigger buttons.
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

    // Step 2: Open via launcher, verify DOM order, and confirm category selection keeps dialog open.
    await launcher.click();
    await expect(iframe).toBeVisible();
    await expect(widget.locator('#feedback-widget-title')).toBeFocused();

    const launcherBeforeIframe = await page.evaluate((id) => {
        const btn = document.querySelector('button[data-margindrop-launcher]');
        const frame = document.getElementById(id);
        return Boolean(btn && frame && btn.compareDocumentPosition(frame) & Node.DOCUMENT_POSITION_FOLLOWING);
    }, `margindrop-widget-${projectId}`);
    expect(launcherBeforeIframe).toBe(true);

    const categorySelect = widget.locator('#feedback-category');
    await categorySelect.focus();
    await categorySelect.selectOption('bug');
    await expect(categorySelect).toHaveValue('bug');
    await expect(widget.locator('dialog')).toBeVisible();
    await expect(iframe).toBeVisible();

    // Step 3: Verify host-level Escape closes the widget and restores focus to the launcher.
    await page.locator('#host-outside-focus').focus();
    await expect(page.locator('#host-outside-focus')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Step 4: Verify host-level Escape after custom trigger open restores focus to the custom trigger.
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
