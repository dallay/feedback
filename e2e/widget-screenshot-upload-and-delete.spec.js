import { randomUUID } from 'node:crypto';
import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl, projectId } from './widget-host.js';

test('bug reports support opt-in screenshot upload, retry after failure, private triage view, and owner deletion', async ({
    page,
}) => {
    const bugMessage = `Bug with screenshot ${randomUUID()}`;
    // Valid 2x2 opaque blue PNG (synthetic fixture, no external files).
    const validPng = Buffer.from(
        'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR4nGPgqrgDRAwQCgAjDgV51ewFyAAAAABJRU5ErkJggg==',
        'base64',
    );

    // Step 1: Verify the screenshot picker is opt-in and visible only for Bug reports.
    await page.addInitScript(() => window.localStorage.setItem('feedback.locale', 'en'));
    await page.goto(hostUrl(allowedOrigin, projectId));
    await page.getByRole('button', { name: 'Share feedback' }).click();

    const widget = page.frameLocator('iframe[title="Share feedback"]');
    const screenshotInput = widget.locator('#feedback-screenshot');

    await expect(screenshotInput).toHaveCount(0);
    await widget.locator('#feedback-category').selectOption('question');
    await expect(screenshotInput).toHaveCount(0);

    await widget.locator('#feedback-category').selectOption('bug');
    await expect(screenshotInput).toBeVisible();

    // Step 2: Verify unsupported SVG rejection, valid PNG preview, and category-switch clearing.
    await screenshotInput.setInputFiles({
        name: 'evil.svg',
        mimeType: 'image/svg+xml',
        buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"></svg>'),
    });
    await expect(widget.locator('#feedback-screenshot-error')).toBeVisible();

    await screenshotInput.setInputFiles({
        name: 'checkout-bug.png',
        mimeType: 'image/png',
        buffer: validPng,
    });
    await expect(widget.locator('#feedback-screenshot-error')).toHaveCount(0);
    await expect(widget.getByAltText('Selected screenshot preview')).toBeVisible();
    await expect(widget.getByText(/checkout-bug\.png/)).toBeVisible();

    await widget.locator('#feedback-category').selectOption('question');
    await expect(screenshotInput).toHaveCount(0);
    await widget.locator('#feedback-category').selectOption('bug');
    await expect(widget.getByAltText('Selected screenshot preview')).toHaveCount(0);

    await screenshotInput.setInputFiles({
        name: 'checkout-bug.png',
        mimeType: 'image/png',
        buffer: validPng,
    });
    await widget.getByLabel('Message').fill(bugMessage);

    // Step 3: Simulate a 503 failure on first upload, confirm preservation, then retry to 201 Created.
    let failedUploadOnce = false;
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() === 'POST' && !failedUploadOnce) {
            failedUploadOnce = true;
            await route.fulfill({
                status: 503,
                contentType: 'application/json',
                body: JSON.stringify({ message: 'Temporary upload error' }),
            });
            return;
        }
        await route.continue();
    });

    const firstAttempt = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await firstAttempt).status()).toBe(503);
    await expect(widget.getByRole('alert')).toBeVisible();
    await expect(widget.getByAltText('Selected screenshot preview')).toBeVisible();

    const retryAttempt = page.waitForResponse(
        (response) =>
            response.url() === `${appUrl}/api/feedback/${projectId}` && response.request().method() === 'POST',
    );
    await widget.getByRole('button', { name: 'Send feedback' }).click();
    expect((await retryAttempt).status()).toBe(201);
    await expect(widget.getByRole('status')).toContainText('Feedback received.');

    // Step 4: Verify private inline triage rendering and denial for unauthenticated attachment requests.
    await page.goto(`${appUrl}/dashboard`);
    const closeTour = page.getByRole('button', { name: 'Close tour' });
    if (await closeTour.isVisible()) {
        await closeTour.click();
    }
    const row = page.getByRole('row').filter({ hasText: bugMessage });
    await row.getByRole('link', { name: 'Open triage' }).click();

    await expect(page.getByText('Screenshot', { exact: true })).toBeVisible();
    await expect(page.getByText(/image\/png/)).toBeVisible();
    await expect(page.getByText(/2 × 2 px/)).toBeVisible();
    const triageImg = page.getByAltText('Bug report screenshot attachment');
    await expect(triageImg).toBeVisible();
    const imgSrc = await triageImg.getAttribute('src');
    expect(imgSrc).toContain('/attachment');
    const naturalWidth = await triageImg.evaluate((el) => el.naturalWidth);
    expect(naturalWidth).toBe(2);

    const anonResponse = await fetch(`${appUrl}${imgSrc}`, { redirect: 'manual' });
    expect(anonResponse.status).not.toBe(200);
    expect(anonResponse.headers.get('content-type') ?? '').not.toContain('image/');

    // Step 5: Verify pending-deletion tombstone on unlink failure and real deletion on retry after recovery.
    const fs = await import('node:fs');
    const path = await import('node:path');
    const attachmentRoot = path.resolve(process.cwd(), 'storage/app/private/feedback-attachments');
    const findStoredFiles = (dir) => {
        if (!fs.existsSync(dir)) {
            return [];
        }
        const results = [];
        for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
            const fullPath = path.join(dir, entry.name);
            if (entry.isDirectory()) {
                results.push(...findStoredFiles(fullPath));
            } else if (entry.isFile()) {
                results.push(fullPath);
            }
        }
        return results;
    };

    const storedFiles = findStoredFiles(attachmentRoot);
    expect(storedFiles.length).toBeGreaterThan(0);
    const latestFile = storedFiles
        .map((filePath) => ({ filePath, mtimeMs: fs.statSync(filePath).mtimeMs }))
        .sort((left, right) => right.mtimeMs - left.mtimeMs)[0].filePath;
    const parentDir = path.dirname(latestFile);

    fs.chmodSync(parentDir, 0o555);
    try {
        const firstDelete = page.waitForResponse(
            (response) => response.url().endsWith(imgSrc) && response.request().method() === 'DELETE',
        );
        await page.getByRole('button', { name: 'Delete screenshot' }).click();
        expect((await firstDelete).status()).toBe(503);
        await expect(page.getByRole('alert')).toContainText('Screenshot deletion is pending');
        expect(fs.existsSync(latestFile)).toBe(true);

        await page.reload();
        await expect(triageImg).toHaveCount(0);
        await expect(page.getByRole('alert')).toContainText('Screenshot deletion is pending');
        await expect(page.getByRole('button', { name: 'Retry deletion' })).toBeVisible();

        const secondDelete = page.waitForResponse(
            (response) => response.url().endsWith(imgSrc) && response.request().method() === 'DELETE',
        );
        await page.getByRole('button', { name: 'Retry deletion' }).click();
        expect((await secondDelete).status()).toBe(503);
        expect(fs.existsSync(latestFile)).toBe(true);
    } finally {
        fs.chmodSync(parentDir, 0o755);
    }

    await page.getByRole('button', { name: 'Retry deletion' }).click();
    await expect(
        page.getByText('Screenshot permanently deleted. The feedback report was kept.', { exact: true }),
    ).toBeVisible();
    await expect(triageImg).toHaveCount(0);
    expect(fs.existsSync(latestFile)).toBe(false);
    await expect(page.getByText(bugMessage, { exact: true })).toBeVisible();
});
