import { expect, test } from './owner-auth.js';
import { allowedOrigin, hostUrl, projectId } from './widget-host.js';

test('launcher keyboard and focus contract works with deferred iframe and custom triggers', async ({ page }) => {
    // Step 1: Load the host page and verify the launcher ARIA attributes with no iframe mounted yet.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin));

    const launcher = page.locator('button[aria-expanded]');
    const expectedId = `margindrop-widget-${projectId}`;
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toHaveAttribute('aria-controls', expectedId);
    await expect(page.locator('iframe')).toHaveCount(0);

    // Step 2: Open via Enter on the launcher -> lazily mounts iframe and moves focus into it.
    await launcher.focus();
    await page.keyboard.press('Enter');
    const iframe = page.locator(`iframe#${expectedId}`);
    const widget = page.frameLocator(`iframe#${expectedId}`);
    await expect(iframe).toBeVisible();
    await expect(launcher).toHaveAttribute('aria-expanded', 'true');
    await expect(iframe).toBeFocused();
    await expect(widget.locator('dialog')).toBeVisible();

    // Step 3: Close via Escape -> hides iframe and restores focus to launcher.
    await widget.getByLabel('Message').focus();
    await page.keyboard.press('Escape');
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Step 4: Re-open via Space and close via the widget's Close button.
    await page.keyboard.press('Space');
    await expect(iframe).toBeVisible();
    await expect(launcher).toHaveAttribute('aria-expanded', 'true');
    await expect(iframe).toBeFocused();

    await widget.getByRole('button', { name: 'Close' }).click();
    await expect(iframe).toBeHidden();
    await expect(launcher).toHaveAttribute('aria-expanded', 'false');
    await expect(launcher).toBeFocused();

    // Step 5: Open via margindrop:open with a custom trigger and verify Escape restores focus to it.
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
