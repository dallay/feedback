import { expect, test } from '@playwright/test';

const enabled = process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';

test('already-redeemed invitation token is rejected with an accessible alert', async ({ page }) => {
    test.skip(
        !enabled || !process.env.E2E_INVITATION_TOKEN,
        'Requires WORKSPACE_INVITATIONS_ENABLED=true and a redeemed E2E_INVITATION_TOKEN.',
    );

    const token = process.env.E2E_INVITATION_TOKEN;

    await test.step('Open /invitations/accept with the already-redeemed invitation token', async () => {
        await page.addInitScript(() => {
            localStorage.setItem('feedback.locale', 'en');
            localStorage.setItem('feedback.owner-tour.auto-started', '1');
        });
        await page.goto(`/invitations/accept#${token}`);
        await expect(page.getByLabel('Your name')).toBeVisible();
    });

    await test.step('Attempt to redeem the used invitation token a second time', async () => {
        await page.getByLabel('Your name').fill('Duplicate Invitee');
        await page.getByLabel('Password').fill('synthetic-password-456');
        await page.getByRole('button', { name: 'Accept invitation' }).click();
    });

    await test.step('Verify the reused token is rejected with an alert and does not redirect to /login', async () => {
        await expect(page.getByRole('alert')).toBeVisible();
        await expect(page).toHaveURL(/\/invitations\/accept$/);
    });
});
