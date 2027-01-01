import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test as ownerTest } from './owner-auth.js';

export const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
export const legacySettingsPath = '/w/legacy/settings';
export const inviteeEmail = 'ci-invitee@example.com';
export const inviteeName = 'Invited browser member';
export const inviteePassword = 'ci-invitee-password-123';
export const ownerName = 'CI owner';

export const multiMemberEnabled =
    process.env.E2E_WORKSPACE_MULTI_MEMBER === '1' && process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';

export function seedInvitationToken() {
    const debugBinary = resolve(process.cwd(), 'target/debug/feedback');
    const releaseBinary = resolve(process.cwd(), 'target/release/feedback');
    const binaryPath = existsSync(debugBinary) ? debugBinary : releaseBinary;
    if (!existsSync(binaryPath)) {
        throw new Error(
            `Built feedback binary not found at ${debugBinary} or ${releaseBinary}. Run \`cargo build\` before running multi-member E2E specs.`,
        );
    }
    const output = execFileSync(binaryPath, ['ci:seed-invitation'], { encoding: 'utf8' });
    const token = output.trim();
    expect(token).toMatch(/^[a-f0-9]{64}$/);
    return token;
}

async function disableTourAndSetEnglish(page) {
    await page.addInitScript(() => {
        if (!window.location.protocol.startsWith('http')) return;
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
}

async function signInAsInvitee(page) {
    await page.goto(new URL('/login', appUrl).toString());
    await page.getByLabel('Email').fill(inviteeEmail);
    await page.getByLabel('Password').fill(inviteePassword);
    await page.getByRole('button', { name: 'Sign in' }).click();
}

export const test = ownerTest.extend({
    memberStorageState: [
        async ({ browser }, use) => {
            if (!multiMemberEnabled) {
                await use(undefined);
                return;
            }

            const context = await browser.newContext({ storageState: { cookies: [], origins: [] } });
            let memberStorageState;
            try {
                const page = await context.newPage();
                await disableTourAndSetEnglish(page);
                await signInAsInvitee(page);
                const signedIn = await page
                    .waitForURL(/\/(dashboard|workspaces)$/, { timeout: 5_000 })
                    .then(() => true)
                    .catch(() => false);

                if (!signedIn) {
                    const token = seedInvitationToken();
                    await page.goto('about:blank');
                    await page.goto(new URL(`/invitations/accept#${token}`, appUrl).toString());
                    await page.getByLabel('Your name').fill(inviteeName);
                    await page.getByLabel('Password').fill(inviteePassword);
                    await page.getByRole('button', { name: 'Accept invitation' }).click();
                    await expect(page).toHaveURL(/\/login$/);
                    await signInAsInvitee(page);
                    await expect(page).toHaveURL(/\/(dashboard|workspaces)$/);
                }

                const { cookies } = await context.storageState();
                memberStorageState = { cookies, origins: [] };
            } finally {
                await context.close();
            }

            await use(memberStorageState);
        },
        { scope: 'worker' },
    ],
    memberPage: async ({ browser, memberStorageState }, use) => {
        if (!memberStorageState) {
            await use(undefined);
            return;
        }
        const context = await browser.newContext({ storageState: memberStorageState });
        try {
            const page = await context.newPage();
            await disableTourAndSetEnglish(page);
            await use(page);
        } finally {
            await context.close();
        }
    },
});

export async function ensureInviteeInLegacyWorkspace(ownerPage, memberPage) {
    await disableTourAndSetEnglish(ownerPage);
    await ownerPage.goto(new URL(legacySettingsPath, appUrl).toString());
    await expect(ownerPage.getByRole('heading', { name: 'Members' })).toBeVisible();

    const memberRow = ownerPage.getByRole('listitem').filter({ hasText: inviteeName });
    if ((await memberRow.count()) === 0) {
        const token = seedInvitationToken();
        await memberPage.goto('about:blank');
        await memberPage.goto(new URL(`/invitations/accept#${token}`, appUrl).toString());
        await memberPage.getByRole('button', { name: 'Accept invitation' }).click();
        await expect(memberPage).toHaveURL(/\/workspaces$/);
        await ownerPage.reload();
    }

    await expect(memberRow).toBeVisible();
    return memberRow;
}

export { expect };
