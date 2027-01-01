import {
    appUrl,
    ensureInviteeInLegacyWorkspace,
    expect,
    inviteeName,
    legacySettingsPath,
    multiMemberEnabled,
    ownerName,
    test,
} from './workspace-member-fixture.js';

test('workspace owner can transfer ownership to another member and hand off management controls', async ({
    page,
    memberPage,
}) => {
    test.skip(!multiMemberEnabled, 'Requires invitations enabled and explicit multi-member opt-in.');

    // Step 1: Ensure the invited member is present in the legacy workspace.
    const memberRow = await ensureInviteeInLegacyWorkspace(page, memberPage);
    let transferred = false;

    try {
        // Step 2: Transfer ownership from CI owner to the invited member.
        page.once('dialog', async (dialog) => {
            expect(dialog.message()).toContain('Transfer ownership');
            await dialog.accept();
        });
        const transferResponse = page.waitForResponse(
            (response) =>
                response.request().method() === 'POST' && response.url().endsWith('/settings/members/transfer'),
        );
        await memberRow.getByRole('button', { name: 'Transfer ownership', exact: true }).click();
        expect((await transferResponse).ok()).toBe(true);
        transferred = true;

        // Step 3: Verify the previous owner loses management sections and the new owner gains them.
        await expect(page.getByRole('heading', { name: 'Members' })).toHaveCount(0);
        await expect(page.getByLabel('Workspace name', { exact: true })).toHaveCount(0);

        await memberPage.goto(new URL(legacySettingsPath, appUrl).toString());
        await expect(memberPage.getByRole('heading', { name: 'Members' })).toBeVisible();
        await expect(memberPage.getByRole('listitem').filter({ hasText: inviteeName })).toContainText('Owner');
        const demotedOwnerRow = memberPage.getByRole('listitem').filter({ hasText: ownerName });
        await expect(demotedOwnerRow).toContainText('Member');
        await expect(demotedOwnerRow.getByRole('button', { name: 'Transfer ownership', exact: true })).toBeVisible();
    } finally {
        // Step 4: Restore ownership to CI owner so subsequent specs see the expected fixture owner.
        if (transferred) {
            await memberPage.goto(new URL(legacySettingsPath, appUrl).toString());
            const demotedOwnerRow = memberPage.getByRole('listitem').filter({ hasText: ownerName });
            if ((await demotedOwnerRow.getByRole('button', { name: 'Transfer ownership', exact: true }).count()) > 0) {
                memberPage.once('dialog', async (dialog) => {
                    await dialog.accept();
                });
                const restoreResponse = memberPage.waitForResponse(
                    (response) =>
                        response.request().method() === 'POST' && response.url().endsWith('/settings/members/transfer'),
                );
                await demotedOwnerRow.getByRole('button', { name: 'Transfer ownership', exact: true }).click();
                expect((await restoreResponse).ok()).toBe(true);
            }
        }
    }
});
