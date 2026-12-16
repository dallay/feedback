import { expect, test } from './owner-auth.js';

const projectName = 'CI widget smoke test';

test('projects use a searchable table instead of a permanent creation form', async ({ context, page }) => {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    await page.goto('/projects');
    if (process.env.PROJECT_TABLE_EVIDENCE === 'before') {
        await page.screenshot({ path: '.tmp/projects-table/before.png', fullPage: true });
    }
    const table = page.getByRole('table', { name: 'Projects' });
    const projectRow = table.getByRole('row', { name: new RegExp(projectName) });
    await expect(projectRow).toBeVisible();
    await projectRow.getByRole('cell').nth(1).click();
    await expect(page).toHaveURL(/\/projects\/\d+$/);
    await page.goto('/projects');
    await expect(page.getByLabel('Project name')).toBeHidden();

    const search = page.getByRole('searchbox', { name: 'Search projects' });
    await search.fill('a project that does not exist');
    await expect(table.getByRole('row', { name: new RegExp(projectName) })).toHaveCount(0);
    await expect(page.getByText('No projects match your search.')).toBeVisible();
    await search.clear();

    const create = page.getByRole('button', { name: 'New project' });
    await create.click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await expect(dialog.getByLabel('Project name')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await expect(create).toBeFocused();

    const rowActions = page.getByRole('button', { name: `Actions for ${projectName}` });
    await rowActions.focus();
    await rowActions.press('Enter');
    const origins = page.getByRole('menuitem', { name: 'Manage website origins' });
    await expect(origins).toHaveAttribute('href', /\/projects\/\d+\?tab=installation#project-origins$/);
    await page.getByRole('menuitem', { name: 'Copy snippet' }).click();
    await expect(page.getByRole('status')).toHaveText('Snippet copied.');
    const snippet = await page.evaluate(() => navigator.clipboard.readText());
    expect(snippet).toMatch(/\/feedback-loader\.js" data-project-id="\d+" async>/);
    await expect(page.getByRole('menu')).toBeHidden();

    if (process.env.PROJECT_TABLE_EVIDENCE === 'after') {
        await page.screenshot({ path: '.tmp/projects-table/after.png', fullPage: true });
    }
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(rowActions).toBeVisible();
    const tableBox = await table.boundingBox();
    expect(tableBox?.y).toBeLessThan(400);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    if (process.env.PROJECT_TABLE_EVIDENCE === 'after') {
        await page.screenshot({ path: '.tmp/projects-table/mobile.png', fullPage: true });
    }
    await page.setViewportSize({ width: 320, height: 768 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    await table.getByRole('link', { name: projectName }).click();
    await expect(page).toHaveURL(/\/projects\/\d+$/);
});

test('create dialog keeps input on validation failure and opens the new project', async ({ page }) => {
    await page.addInitScript(() => {
        localStorage.setItem('feedback.locale', 'en');
        localStorage.setItem('feedback.theme', 'dark');
        localStorage.setItem('feedback.owner-tour.auto-started', '1');
    });
    await page.goto('/projects');
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    const name = dialog.getByLabel('Project name');
    const origin = dialog.getByLabel('Website origin');
    const submit = dialog.getByRole('button', { name: 'Create project' });
    await name.fill('Projects table test');
    await origin.fill('https://margindrop-table-test.example.test/path');
    await submit.click();
    await expect(origin).toHaveAttribute('aria-invalid', 'true');
    await expect(origin).toBeFocused();
    await expect(name).toHaveValue('Projects table test');
    await origin.fill('https://margindrop-table-test.example.test');
    if (process.env.PROJECT_TABLE_EVIDENCE === 'after') {
        await page.screenshot({ path: '.tmp/projects-table/create-mobile-dark.png', fullPage: true });
    }
    await submit.click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    await expect(page.getByRole('heading', { name: 'Projects table test', exact: true })).toBeVisible();
    await page.getByRole('tab', { name: 'Appearance' }).click();
    const label = page.getByLabel('Button label (English)');
    await label.fill('Leave a suggestion');
    await page.getByRole('button', { name: 'Save appearance' }).click();
    await expect(page.getByRole('status')).toContainText('Appearance saved.');
    await expect(page.getByRole('tab', { name: 'Appearance' })).toHaveAttribute('aria-selected', 'true');
    await page.reload();
    await expect(label).toHaveValue('Leave a suggestion');
    await page.goto('/projects');
    await expect(page.getByRole('link', { name: 'Projects table test', exact: true })).toBeVisible();
});
