import { expect, test } from './owner-auth.js';
import { allowedOrigin, appUrl, hostUrl, projectId } from './widget-host.js';

test('validates first invalid control, links aria-describedby, and blocks malformed optional email before POST', async ({
    page,
}) => {
    const feedbackPosts = [];
    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() !== 'POST') {
            await route.continue();
            return;
        }
        feedbackPosts.push(route.request().postDataJSON());
        await route.fulfill({
            status: 201,
            contentType: 'application/json',
            headers: { 'Access-Control-Allow-Origin': allowedOrigin },
            body: JSON.stringify({ message: 'Feedback received.' }),
        });
    });

    // Step 1: Open the English widget and verify empty submission focuses category with aria-describedby.
    await page.goto(hostUrl(allowedOrigin, projectId, { locale: 'en' }));
    await page.getByRole('button', { name: 'Share feedback' }).click();
    const widget = page.frameLocator('iframe[title="Share feedback"]');
    const category = widget.locator('#feedback-category');
    const message = widget.locator('#feedback-message');
    const email = widget.locator('#feedback-email');
    const sendButton = widget.getByRole('button', { name: 'Send feedback' });

    await sendButton.click();
    await expect(category).toHaveAttribute('aria-invalid', 'true');
    await expect(category).toHaveAttribute('aria-describedby', 'feedback-category-error');
    await expect(widget.locator('#feedback-category-error')).toHaveText('Choose a valid feedback category.');
    await expect(category).toBeFocused();
    expect(feedbackPosts).toHaveLength(0);

    // Step 2: Select a category with an empty message and verify message validation and focus.
    await category.selectOption('bug');
    await sendButton.click();
    await expect(message).toHaveAttribute('aria-invalid', 'true');
    await expect(message).toHaveAttribute('aria-describedby', 'feedback-message-error feedback-message-counter');
    await expect(widget.locator('#feedback-message-error')).toHaveText('Enter a message.');
    await expect(message).toBeFocused();
    expect(feedbackPosts).toHaveLength(0);

    // Step 3: Verify malformed optional email is blocked client-side before POST with preserved fields.
    await message.fill('Reproducible issue details');
    await email.fill('  not-an-email  ');
    await sendButton.click();
    await expect(email).toHaveAttribute('aria-invalid', 'true');
    await expect(email).toHaveAttribute('aria-describedby', 'feedback-email-error');
    await expect(widget.locator('#feedback-email-error')).toHaveText('Check the email address and try again.');
    await expect(email).toBeFocused();
    await expect(category).toHaveValue('bug');
    await expect(message).toHaveValue('Reproducible issue details');
    await expect(email).toHaveValue('not-an-email');
    expect(feedbackPosts).toHaveLength(0);

    // Step 4: Verify valid email and omitted optional email both submit cleanly.
    await email.fill('visitor@example.com');
    await sendButton.click();
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    expect(feedbackPosts).toHaveLength(1);
    expect(feedbackPosts[0].email).toBe('visitor@example.com');

    await widget.getByRole('button', { name: 'Send another message' }).click();
    await category.selectOption('bug');
    await message.fill('Feedback without optional email');
    await sendButton.click();
    await expect(widget.getByRole('status')).toContainText('Feedback received.');
    expect(feedbackPosts).toHaveLength(2);
    expect(feedbackPosts[1].email).toBeUndefined();

    // Step 5: Verify localized Spanish malformed email validation also blocks POST and preserves fields.
    await page.goto(hostUrl(allowedOrigin, projectId, { locale: 'es' }));
    await page.getByRole('button', { name: 'Compartir comentarios' }).click();
    const esWidget = page.frameLocator('iframe[title="Compartir comentarios"]');
    const esCategory = esWidget.locator('#feedback-category');
    const esMessage = esWidget.locator('#feedback-message');
    const esEmail = esWidget.locator('#feedback-email');

    await esCategory.selectOption({ label: 'Error' });
    await esMessage.fill('Detalles del problema');
    await esEmail.fill('correo-invalido');
    await esWidget.getByRole('button', { name: 'Enviar comentario' }).click();

    await expect(esEmail).toHaveAttribute('aria-invalid', 'true');
    await expect(esEmail).toHaveAttribute('aria-describedby', 'feedback-email-error');
    await expect(esWidget.locator('#feedback-email-error')).toHaveText(
        'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    );
    await expect(esEmail).toBeFocused();
    await expect(esCategory).toHaveValue('bug');
    await expect(esMessage).toHaveValue('Detalles del problema');
    await expect(esEmail).toHaveValue('correo-invalido');
    expect(feedbackPosts).toHaveLength(2);
});
