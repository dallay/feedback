import { test } from '@playwright/test';
import { verifyRejectedInvitationToken } from './negative-path-helpers.js';

const enabled = process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';

test('already-redeemed invitation token is rejected with an accessible alert', async ({ page }) => {
    test.skip(
        !enabled || !process.env.E2E_INVITATION_TOKEN,
        'Requires WORKSPACE_INVITATIONS_ENABLED=true and a redeemed E2E_INVITATION_TOKEN.',
    );

    const token = process.env.E2E_INVITATION_TOKEN;

    await test.step('Attempt to redeem the used invitation token a second time and verify rejection', async () => {
        await verifyRejectedInvitationToken(page, {
            token,
            name: 'Duplicate Invitee',
            password: 'synthetic-password-456',
        });
    });
});
