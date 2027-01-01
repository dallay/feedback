import { expect, test } from './owner-auth.js';
import { assertLocalizedWidgetErrorMapping } from './widget-host.js';

test('maps structured errors, preserves inputs, counts characters, and confirms submission in es', async ({ page }) => {
    // Step 1: Verify Spanish structured error mapping, draft preservation, live counter, and confirmation reset.
    const widget = await assertLocalizedWidgetErrorMapping(page, {
        locale: 'es',
        toggleName: 'Compartir comentarios',
        categoryBug: 'Error',
        contextLabel: 'Incluir contexto de reproducción',
        messageLabel: 'Mensaje',
        emailLabel: 'Correo electrónico (opcional)',
        replyConsentLabel: 'Quiero recibir una respuesta por correo electrónico.',
        sendButton: 'Enviar comentario',
        sendAnotherButton: 'Enviar otro mensaje',
        closeButton: 'Cerrar',
        successText: 'Recibimos tus comentarios.',
        initialCounter: '0 / 2.000 caracteres',
        typedCounter: '16 / 2.000 caracteres',
    });
    await expect(widget.getByLabel('Mensaje')).toHaveValue('');
    await expect(widget.getByText('0 / 2.000 caracteres', { exact: true })).toBeVisible();
});
