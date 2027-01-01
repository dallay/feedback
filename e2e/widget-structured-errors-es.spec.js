import { test } from './owner-auth.js';
import { assertLocalizedWidgetErrorMapping } from './widget-host.js';

test('maps structured errors, preserves inputs, counts characters, and confirms submission in es', async ({ page }) => {
    // Verify Spanish structured error mapping, draft preservation, live counter, and confirmation reset.
    await assertLocalizedWidgetErrorMapping(page, {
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
});
