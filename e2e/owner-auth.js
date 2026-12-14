import { expect as playwrightExpect, test as playwrightTest } from '@playwright/test';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';

export const test = playwrightTest.extend({
    ownerStorageState: [
        async ({ browser }, use) => {
            const context = await browser.newContext();
            let ownerStorageState;

            try {
                const page = await context.newPage();
                await page.goto(new URL('/login', appUrl).toString());
                await page.getByLabel('Email').fill('ci-owner@example.com');
                await page.getByLabel('Password').fill('ci-e2e-password');
                await page.getByRole('button', { name: 'Sign in' }).click();
                await playwrightExpect(page).toHaveURL(new URL('/dashboard', appUrl).toString());
                const { cookies } = await context.storageState();
                ownerStorageState = { cookies, origins: [] };
            } finally {
                await context.close();
            }

            await use(ownerStorageState);
        },
        { scope: 'worker' },
    ],
    storageState: async ({ ownerStorageState }, use) => {
        await use(ownerStorageState);
    },
});

export { expect } from '@playwright/test';
