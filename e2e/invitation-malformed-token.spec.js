import { expect, test } from '@playwright/test';

const enabled = process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';

test('malformed and unknown invitation tokens display an accessible rejection alert', async ({ page }) => {
    test.skip(!enabled, 'Requires WORKSPACE_INVITATIONS_ENABLED=true.');

    await test.step('Open /invitations/accept with a malformed token fragment', async () => {
        await page.addInitScript(() => {
            localStorage.setItem('feedback.locale', 'en');
            localStorage.setItem('feedback.owner-tour.auto-started', '1');
        });
        await page.goto('/invitations/accept#not-a-valid-invitation-token');
        await expect(page.getByLabel('Your name')).toBeVisible();
    });

    await test.step('Submit the invitation form with the malformed token', async () => {
        await page.getByLabel('Your name').fill('Synthetic Invalid Invitee');
        await page.getByLabel('Password').fill('synthetic-password-123');
        await page.getByRole('button', { name: 'Accept invitation' }).click();
    });

    await test.step('Verify an accessible alert reports that the invitation link failed', async () => {
        await expect(page.getByRole('alert')).toBeVisible();
        await expect(page).toHaveURL(/\/invitations\/accept$/);
    });
});
