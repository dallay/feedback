import {
    appUrl,
    ensureInviteeInLegacyWorkspace,
    expect,
    inviteeName,
    legacySettingsPath,
    multiMemberEnabled,
    test,
} from './workspace-member-fixture.js';

test('workspace owner can remove another member from workspace settings', async ({ page, memberPage }) => {
    test.skip(!multiMemberEnabled, 'Requires invitations enabled and explicit multi-member opt-in.');

    // Step 1: Ensure the invited member is present in the legacy workspace and open settings as owner.
    const memberRow = await ensureInviteeInLegacyWorkspace(page, memberPage);
    await expect(memberRow).toContainText('Member');

    // Step 2: Confirm the remove dialog and click Remove on the invited member.
    page.once('dialog', async (dialog) => {
        expect(dialog.message()).toContain('Remove');
        await dialog.accept();
    });
    const removeResponse = page.waitForResponse(
        (response) => response.request().method() === 'POST' && response.url().endsWith('/settings/members/remove'),
    );
    await memberRow.getByRole('button', { name: 'Remove', exact: true }).click();
    expect((await removeResponse).ok()).toBe(true);

    // Step 3: Verify the member disappears from the owner's list and loses access to the workspace.
    await expect(page.getByRole('listitem').filter({ hasText: inviteeName })).toHaveCount(0);
    const removedAccess = await memberPage.goto(new URL(legacySettingsPath, appUrl).toString());
    expect(removedAccess?.status()).toBe(404);
});
