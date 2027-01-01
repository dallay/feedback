import {
    appUrl,
    ensureInviteeInLegacyWorkspace,
    expect,
    inviteeName,
    legacySettingsPath,
    multiMemberEnabled,
    test,
} from './workspace-member-fixture.js';

test('non-sole-owner member can leave a shared workspace without archiving it', async ({ page, memberPage }) => {
    test.skip(!multiMemberEnabled, 'Requires invitations enabled and explicit multi-member opt-in.');

    // Step 1: Ensure the invited member belongs to the legacy workspace alongside the owner.
    await ensureInviteeInLegacyWorkspace(page, memberPage);

    // Step 2: Open workspace settings as the non-owner member and verify only non-destructive leave is offered.
    await memberPage.goto(new URL(legacySettingsPath, appUrl).toString());
    await expect(memberPage.getByRole('heading', { name: 'Members' })).toHaveCount(0);
    await expect(memberPage.getByRole('button', { name: 'Delete permanently', exact: true })).toHaveCount(0);

    // Step 3: Confirm the non-sole-owner leave dialog and verify redirect to /workspaces.
    memberPage.once('dialog', async (dialog) => {
        expect(dialog.message()).toBe('Leave this workspace?');
        await dialog.accept();
    });
    const leaveResponse = memberPage.waitForResponse(
        (response) => response.request().method() === 'POST' && response.url().endsWith('/settings/leave'),
    );
    await memberPage.getByRole('button', { name: 'Leave workspace', exact: true }).click();
    expect((await leaveResponse).ok()).toBe(true);
    await expect(memberPage).toHaveURL(new URL('/workspaces', appUrl).href);
    await expect(memberPage.getByRole('listitem').filter({ hasText: 'Default workspace' })).toHaveCount(0);

    // Step 4: Verify the owner still retains the active workspace without the departed member.
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Members' })).toBeVisible();
    await expect(page.getByRole('listitem').filter({ hasText: inviteeName })).toHaveCount(0);
});
