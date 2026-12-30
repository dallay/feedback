export const reproductionContextLabels = {
    pagePath: ['Page path', 'Ruta de la página'],
    pathOmitted: [
        'Omitted because this route has dynamic segments.',
        'Omitida porque esta ruta tiene segmentos dinámicos.',
    ],
    appVersion: ['App version', 'Versión de la aplicación'],
    viewport: ['Approximate viewport', 'Tamaño aproximado de la ventana'],
} as const;

const widgetCategoryMessages = {
    'category.bug': ['Bug', 'Error'],
    'category.feature': ['Feature request', 'Idea o mejora'],
    'category.question': ['Question', 'Pregunta'],
    'category.praise': ['Praise', 'Elogio'],
    'error.feedbackMessage': [
        'Enter a message with no more than 2,000 characters.',
        'Escribe un mensaje de 2.000 caracteres o menos.',
    ],
    'error.feedbackEmail': [
        'Check the email address and try again.',
        'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    ],
    'error.feedbackCategory': ['Choose a valid feedback category.', 'Elige una categoría de comentarios válida.'],
} as const;

const widgetFormMessages = {
    'widget.title': ['Share feedback', 'Compartir comentarios'],
    'widget.close': ['Close feedback', 'Cerrar comentarios'],
    'widget.description': [
        'Tell us what would make your experience better.',
        'Cuéntanos qué mejoraría tu experiencia.',
    ],
    'widget.openAllowed': [
        'Open this widget from an allowed website to send feedback.',
        'Abre este widget desde un sitio web autorizado para enviar comentarios.',
    ],
    'widget.categoryLabel': ['Category', 'Categoría'],
    'widget.categoryPlaceholder': ['Choose a category', 'Elige una categoría'],
    'widget.messageLabel': ['Message', 'Mensaje'],
    'widget.messagePlaceholder': ['What should we know?', '¿Qué deberíamos saber?'],
    'widget.emailLabel': ['Email (optional)', 'Correo electrónico (opcional)'],
} as const;

const widgetContextMessages = {
    'widget.emailPlaceholder': ['you@example.com', 'tu@ejemplo.com'],
    'widget.replyConsent': ['I would like a reply by email.', 'Quiero recibir una respuesta por correo electrónico.'],
    'widget.replyConsentDescription': [
        'To request a reply, enter your email. You can submit feedback without it.',
        'Para solicitar una respuesta, escribe tu correo. Puedes enviar comentarios sin ese dato.',
    ],
    'widget.contextInclude': ['Include reproduction context', 'Incluir contexto de reproducción'],
    'widget.contextDescription': [
        'We read this only when you opt in. We show a safe page path, configured app version, and approximate viewport. We never collect cookies, browser storage, console output, or page contents.',
        'Solo lo leemos si eliges incluirlo. Mostramos una ruta segura, la versión configurada y el tamaño aproximado de la ventana. Nunca recopilamos cookies, almacenamiento del navegador, consola ni contenido de la página.',
    ],
    'widget.contextLoading': ['Loading context preview…', 'Cargando vista previa del contexto…'],
    'widget.contextUnavailable': [
        'Context is unavailable. Turn this option off to submit without it.',
        'El contexto no está disponible. Desactiva esta opción para enviar el reporte sin él.',
    ],
    'widget.contextPreview': ['Context preview', 'Vista previa del contexto'],
    'widget.contextPagePath': reproductionContextLabels.pagePath,
    'widget.contextPathOmitted': reproductionContextLabels.pathOmitted,
    'widget.contextAppVersion': reproductionContextLabels.appVersion,
    'widget.contextViewport': reproductionContextLabels.viewport,
} as const;

const widgetValidationMessages = {
    'widget.replyEmailRequired': [
        'Enter your email address to request a reply.',
        'Escribe tu correo electrónico para solicitar una respuesta.',
    ],
    'widget.submitFailed': ['Submission failed', 'No se pudo enviar'],
    'widget.sending': ['Sending…', 'Enviando…'],
    'widget.send': ['Send feedback', 'Enviar comentario'],
    'widget.messageRequired': ['Enter a message.', 'Escribe un mensaje.'],
    'widget.messageTooLong': [
        'Message must be 2,000 characters or fewer.',
        'El mensaje no puede superar los 2.000 caracteres.',
    ],
    'widget.emailTooLong': [
        'Email must be 254 characters or fewer.',
        'El correo electrónico no puede superar los 254 caracteres.',
    ],
    'widget.characters': ['characters', 'caracteres'],
} as const;

const widgetErrorMessages = {
    'widget.requestFailed': [
        'The message could not be submitted. Please try again.',
        'No se pudo enviar el mensaje. Inténtalo de nuevo.',
    ],
    'widget.rateLimited': [
        'You have reached the limit of 5 submissions per minute. Wait a minute and try again.',
        'Alcanzaste el límite de 5 envíos por minuto. Espera un minuto e inténtalo de nuevo.',
    ],
    'widget.originNotAllowed': [
        'This website is not authorized to send feedback here. Contact the site owner if this keeps happening.',
        'Este sitio web no está autorizado para enviar comentarios aquí. Contacta al propietario del sitio si el problema continúa.',
    ],
    'widget.reproductionContextFailed': [
        'The attached reproduction context could not be accepted. Turn off reproduction context and try again.',
        'No se pudo aceptar el contexto de reproducción adjunto. Desactiva el contexto de reproducción e inténtalo de nuevo.',
    ],
    'widget.serviceUnavailable': [
        'The feedback service is temporarily unavailable. Your message is still here. Try again in a moment.',
        'El servicio de comentarios no está disponible temporalmente. Tu mensaje sigue aquí. Inténtalo de nuevo en un momento.',
    ],
    'widget.networkError': [
        'Could not reach the feedback service. Check your connection and try again.',
        'No se pudo conectar con el servicio de comentarios. Revisa tu conexión e inténtalo de nuevo.',
    ],
    'widget.verificationFailed': [
        'Verification could not be completed. Your message is still here. Try again.',
        'No se pudo completar la verificación. Tu mensaje sigue aquí. Inténtalo de nuevo.',
    ],
    'widget.timedOut': [
        'The submission timed out. Please try again.',
        'Se agotó el tiempo de envío. Inténtalo de nuevo.',
    ],
} as const;

const widgetScreenshotMessages = {
    'widget.screenshotLabel': ['Screenshot (optional)', 'Captura de pantalla (opcional)'],
    'widget.screenshotDescription': [
        'Attach or paste one PNG, JPEG, or WebP image up to 5 MiB.',
        'Adjunta o pega una imagen PNG, JPEG o WebP de hasta 5 MiB.',
    ],
    'widget.screenshotChoose': ['Choose image', 'Elegir imagen'],
    'widget.screenshotPasteHint': [
        'You can also paste an image from your clipboard while Bug is selected.',
        'También puedes pegar una imagen desde el portapapeles mientras Error está seleccionado.',
    ],
    'widget.screenshotPreviewAlt': ['Selected screenshot preview', 'Vista previa de la captura seleccionada'],
    'widget.screenshotRemove': ['Remove', 'Quitar'],
    'widget.screenshotInvalidType': ['Choose a PNG, JPEG, or WebP image.', 'Elige una imagen PNG, JPEG o WebP.'],
    'widget.screenshotTooLarge': ['Screenshot must be 5 MiB or smaller.', 'La captura debe pesar 5 MiB o menos.'],
    'widget.screenshotServerInvalid': [
        'Upload a valid PNG, JPEG, or WebP screenshot up to 5 MiB.',
        'Sube una captura válida en PNG, JPEG o WebP de hasta 5 MiB.',
    ],
} as const;

const widgetConfirmationMessages = {
    'widget.success': ['Feedback received.', 'Recibimos tus comentarios.'],
    'widget.confirmationDescription': [
        'Thank you for sharing your feedback. The team will review your message.',
        'Gracias por compartir tus comentarios. El equipo revisará tu mensaje.',
    ],
    'widget.sendAnother': ['Send another message', 'Enviar otro mensaje'],
    'widget.closePanel': ['Close', 'Cerrar'],
} as const;

export const widgetMessages = {
    ...widgetCategoryMessages,
    ...widgetFormMessages,
    ...widgetContextMessages,
    ...widgetScreenshotMessages,
    ...widgetValidationMessages,
    ...widgetErrorMessages,
    ...widgetConfirmationMessages,
} as const;
