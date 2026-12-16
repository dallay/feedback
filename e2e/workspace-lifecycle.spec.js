import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';

const appUrl = new URL(process.env.APP_URL ?? 'http://127.0.0.1:8000');
const disposable =
    process.env.E2E_WORKSPACE_LIFECYCLE === '1' &&
    ['127.0.0.1', 'localhost', '[::1]'].includes(appUrl.hostname) &&
    /^[1-9][0-9]*$/.test(process.env.WORKSPACE_CREATOR_USER_ID ?? '');

test('a sole owner can rename, archive, restore, and confirm deletion of an isolated workspace', async ({ page }) => {
    test.skip(!disposable, 'Requires the disposable loopback operator fixture and explicit opt-in.');
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });

    const slug = `lifecycle-${randomUUID().slice(0, 8)}`;
    const initialName = `Lifecycle fixture ${slug}`;
    const finalName = `Renamed ${slug}`;
    const settings = `/w/${slug}/settings`;

    await page.goto('/workspaces/new');
    await page.getByLabel('Workspace name', { exact: true }).fill(initialName);
    await page.getByLabel('Workspace URL identifier').fill(slug);
    await page.getByRole('button', { name: 'Create workspace' }).click();
    await expect(page).toHaveURL(new URL(`/w/${slug}/dashboard`, appUrl).href);

    await page.goto('/workspaces');
    const active = page.getByRole('listitem').filter({ hasText: initialName });
    await active.getByRole('link', { name: 'Workspace settings' }).click();
    await expect(page).toHaveURL(new URL(settings, appUrl).href);
    const name = page.getByLabel('Workspace name', { exact: true });
    await expect(name).toHaveValue(initialName);
    await name.fill(finalName);
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(page.getByText(finalName, { exact: true }).first()).toBeVisible();

    page.once('dialog', async (dialog) => {
        expect(dialog.message()).toContain('30 days');
        await dialog.accept();
    });
    await page.getByRole('button', { name: 'Leave workspace' }).click();
    await expect(page).toHaveURL(new URL('/workspaces', appUrl).href);
    await expect(page.getByRole('listitem').filter({ hasText: finalName })).toHaveCount(0);

    await page.getByRole('link', { name: 'Archived workspaces' }).click();
    const archived = page.getByRole('listitem').filter({ hasText: finalName });
    await expect(archived.getByText(/Scheduled deletion:/)).toBeVisible();
    const restored = page.waitForResponse(
        (response) =>
            response.request().method() === 'POST' && response.url().endsWith(`/workspaces/archived/${slug}/restore`),
    );
    await archived.getByRole('button', { name: 'Restore', exact: true }).click();
    expect((await restored).ok()).toBe(true);
    await page.goto(settings);
    await expect(name).toHaveValue(finalName);

    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'Delete permanently', exact: true }).click();
    await expect(page.getByText(/permanently deletes projects and feedback/)).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    const password = page.getByLabel('Current password');
    const confirmDeletion = page.getByRole('button', { name: 'Confirm permanent deletion' });
    await password.fill('deliberately-wrong-fixture-password');
    await confirmDeletion.click();
    await expect(password).toHaveAttribute('aria-invalid', 'true');
    await expect(page.getByRole('alert')).toContainText('The password is incorrect.');
    await expect(password).toHaveValue('');

    await password.fill('ci-e2e-password');
    await confirmDeletion.click();
    await expect(page).toHaveURL(new URL('/workspaces', appUrl).href);
    await expect(page.getByRole('listitem').filter({ hasText: finalName })).toHaveCount(0);
    await page.getByRole('link', { name: 'Archived workspaces' }).click();
    await expect(page.getByRole('listitem').filter({ hasText: finalName })).toHaveCount(0);
});
