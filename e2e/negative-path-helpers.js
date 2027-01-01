import { expect } from '@playwright/test';

export async function prepareEnglishLocale(page) {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
}

export async function verifyRejectedInvitationToken(page, { token, name, password }) {
    await prepareEnglishLocale(page);
    await page.goto(`/invitations/accept#${token}`);
    await expect(page.getByLabel('Your name')).toBeVisible();
    await page.getByLabel('Your name').fill(name);
    await page.getByLabel('Password').fill(password);
    await page.getByRole('button', { name: 'Accept invitation' }).click();
    await expect(page.getByRole('alert')).toBeVisible();
    await expect(page).toHaveURL(/\/invitations\/accept$/);
}
