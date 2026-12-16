import { expect, test } from './owner-auth.js';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';

test('owner can configure a signed webhook and view its signing key only once', async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill('Webhook settings test');
    await dialog.getByLabel('Website origin').fill('https://customer.example');
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const projectId = new URL(page.url()).pathname.split('/').at(-1);

    await page.getByRole('tab', { name: 'Webhooks' }).click();
    await expect(page.getByRole('heading', { name: 'Signed webhook' })).toBeVisible();
    await page.getByLabel('HTTPS endpoint URL').fill('https://hooks.example.test/events');
    await page.getByRole('button', { name: 'Save endpoint' }).click();

    const signingKey = page.getByText(/^whsec_[0-9a-f]{64}$/);
    await expect(signingKey).toBeVisible();
    const firstKey = (await signingKey.textContent())?.trim();
    expect(firstKey).toMatch(/^whsec_[0-9a-f]{64}$/);

    await page.getByRole('tab', { name: 'Feedback' }).click();
    await expect(signingKey).toBeHidden();
    const statusFilters = page.getByRole('group', { name: 'Filter feedback by status' });
    const filterResponse = page.waitForResponse((response) => {
        const responseUrl = new URL(response.url());
        return (
            response.request().method() === 'GET' &&
            responseUrl.pathname.endsWith(`/projects/${projectId}`) &&
            responseUrl.searchParams.get('status') === 'resolved' &&
            response.headers()['x-inertia'] === 'true'
        );
    });
    await statusFilters.getByRole('button', { name: 'Resolved' }).click();
    const filteredProject = await filterResponse;
    const filteredProps = await filteredProject.json();
    expect(filteredProps.props.selectedStatus).toBe('resolved');
    await expect(statusFilters.getByRole('button', { name: 'Resolved' })).toHaveAttribute('aria-pressed', 'true');

    await page.getByRole('tab', { name: 'Webhooks' }).click();
    await page.getByRole('button', { name: 'Rotate signing key' }).click();
    const rotateDialog = page.getByRole('alertdialog', { name: 'Rotate this signing key?' });
    await expect(rotateDialog).toBeVisible();
    const projectResponse = page.waitForResponse((response) => {
        const responseUrl = new URL(response.url());
        return (
            response.request().method() === 'GET' &&
            responseUrl.pathname.endsWith(`/projects/${projectId}`) &&
            !responseUrl.searchParams.has('status') &&
            response.headers()['x-inertia'] === 'true'
        );
    });
    await rotateDialog.getByRole('button', { name: 'Rotate signing key', exact: true }).click();
    const updatedProject = await projectResponse;
    const updatedProps = await updatedProject.json();
    expect(updatedProps.props.selectedStatus).toBe('all');
    await expect(signingKey).not.toHaveText(firstKey);
    const rotatedKey = (await signingKey.textContent())?.trim();
    expect(rotatedKey).not.toBe(firstKey);

    await page.getByRole('link', { name: 'Failed deliveries' }).click();
    await expect(page).toHaveURL(/deliveries=failed$/);
    await expect(signingKey).toBeHidden();
    let projectRequests = 0;
    page.on('request', (request) => {
        if (/\/projects\/\d+\?tab=webhooks$/.test(request.url())) {
            projectRequests++;
        }
    });
    await page.goBack();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=webhooks$/);
    await expect(signingKey).toBeHidden();

    expect(projectRequests).toBe(0);

    await page.reload();
    await expect(signingKey).toBeHidden();
    await page.getByRole('button', { name: 'Disable endpoint' }).click();
    const disableDialog = page.getByRole('alertdialog', { name: 'Disable this webhook endpoint?' });
    await expect(disableDialog).toBeVisible();
    await disableDialog.getByRole('button', { name: 'Disable endpoint', exact: true }).click();
    await expect(page.getByText('Disabled', { exact: true })).toBeVisible();
});

test('owner sees failed delivery states and cannot retry with an inactive webhook', async ({ page }) => {
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(`${appUrl}/dashboard`);
    await page.goto(`${appUrl}/projects`);
    await page.getByRole('button', { name: 'New project' }).click();
    const dialog = page.getByRole('dialog', { name: 'Create a project' });
    await dialog.getByLabel('Project name').fill('Empty failed deliveries test');
    await dialog.getByLabel('Website origin').fill('https://failed-deliveries.example');
    await dialog.getByRole('button', { name: 'Create project' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=installation$/);
    const projectId = Number(new URL(page.url()).pathname.split('/').at(-1));

    await page.getByRole('tab', { name: 'Webhooks' }).click();
    await page.getByLabel('HTTPS endpoint URL').fill('https://hooks.example.test/events');
    await page.getByRole('button', { name: 'Save endpoint' }).click();
    // Inertia cancels a pending save when the next navigation starts.
    await expect(page.getByRole('button', { name: 'Disable endpoint' })).toBeVisible();
    await page.getByRole('link', { name: 'Failed deliveries' }).click();
    await expect(page).toHaveURL(/deliveries=failed$/);
    await expect(page.getByText('No failed deliveries.', { exact: true })).toBeVisible();

    await page.getByRole('link', { name: 'Recent deliveries' }).click();
    await expect(page).toHaveURL(/\/projects\/\d+\?tab=webhooks$/);
    await page.getByRole('button', { name: 'Disable endpoint' }).click();
    const disableDialog = page.getByRole('alertdialog', { name: 'Disable this webhook endpoint?' });
    await expect(disableDialog).toBeVisible();
    await disableDialog.getByRole('button', { name: 'Disable endpoint', exact: true }).click();
    await expect(page.getByText('Disabled', { exact: true })).toBeVisible();
    await page.route('**/projects/**', async (route) => {
        const url = new URL(route.request().url());
        if (url.searchParams.get('deliveries') !== 'failed') {
            await route.continue();
            return;
        }

        const response = await route.fetch();
        const pageData = await response.json();
        pageData.props.webhookDeliveries = [
            {
                id: 999999,
                project_id: projectId,
                feedback_id: 1,
                event_type: 'feedback.submitted',
                category: 'bug',
                previous_status: null,
                status: 'new',
                delivery_status: 'failed',
                attempts: 3,
                failure_detail: 'delivery failed',
                created_at: new Date().toISOString(),
                delivered_at: null,
            },
        ];
        await route.fulfill({ response, json: pageData });
    });
    await page.getByRole('link', { name: 'Failed deliveries' }).click();
    await expect(page).toHaveURL(/deliveries=failed$/);
    await expect(page.getByRole('button', { name: 'Retry delivery' })).toBeDisabled();
    await expect(page.getByText('Activate the webhook endpoint before retrying.', { exact: true })).toBeVisible();
});
