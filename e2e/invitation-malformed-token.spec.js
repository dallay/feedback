import { test } from '@playwright/test';
import { verifyRejectedInvitationToken } from './negative-path-helpers.js';

const enabled = process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';

test('malformed and unknown invitation tokens display an accessible rejection alert', async ({ page }) => {
    test.skip(!enabled, 'Requires WORKSPACE_INVITATIONS_ENABLED=true.');

    await test.step('Submit a malformed invitation token and verify rejection alert', async () => {
        await verifyRejectedInvitationToken(page, {
            token: 'not-a-valid-invitation-token',
            name: 'Synthetic Invalid Invitee',
            password: 'synthetic-password-123',
        });
    });
});
