import { ref } from 'vue';

export type Locale = 'en' | 'es';

const en = {
    'category.bug': 'Bug',
    'category.feature': 'Feature request',
    'category.question': 'Question',
    'category.praise': 'Praise',
    'error.feedbackMessage': 'Enter a message with no more than 2,000 characters.',
    'error.feedbackEmail': 'Check the email address and try again.',
    'error.feedbackCategory': 'Choose a valid feedback category.',
    'widget.title': 'Share feedback',
    'widget.close': 'Close feedback',
    'widget.description': 'Tell us what would make your experience better.',
    'widget.openAllowed': 'Open this widget from an allowed website to send feedback.',
    'widget.categoryLabel': 'Category',
    'widget.categoryPlaceholder': 'Choose a category',
    'widget.messageLabel': 'Message',
    'widget.messagePlaceholder': 'What should we know?',
    'widget.emailLabel': 'Email (optional)',
    'widget.emailPlaceholder': 'you@example.com',
    'widget.replyConsent': 'I would like a reply by email.',
    'widget.replyConsentDescription': 'To request a reply, enter your email. You can submit feedback without it.',
    'widget.contextInclude': 'Include reproduction context',
    'widget.contextDescription':
        'We read this only when you opt in. We show a safe page path, configured app version, and approximate viewport. We never collect cookies, browser storage, console output, or page contents.',
    'widget.contextLoading': 'Loading context preview…',
    'widget.contextUnavailable': 'Context is unavailable. Turn this option off to submit without it.',
    'widget.contextPreview': 'Context preview',
    'widget.contextPagePath': 'Page path',
    'widget.contextPathOmitted': 'Omitted because this route has dynamic segments.',
    'widget.contextAppVersion': 'App version',
    'widget.contextViewport': 'Approximate viewport',
    'widget.replyEmailRequired': 'Enter your email address to request a reply.',
    'widget.submitFailed': 'Submission failed',
    'widget.sending': 'Sending…',
    'widget.send': 'Send feedback',
    'widget.messageRequired': 'Enter a message.',
    'widget.messageTooLong': 'Message must be 2,000 characters or fewer.',
    'widget.emailTooLong': 'Email must be 254 characters or fewer.',
    'widget.characters': 'characters',
    'widget.requestFailed': 'The message could not be submitted. Please try again.',
    'widget.rateLimited': 'You have reached the limit of 5 submissions per minute. Wait a minute and try again.',
    'widget.originNotAllowed':
        'This website is not authorized to send feedback here. Contact the site owner if this keeps happening.',
    'widget.reproductionContextFailed':
        'The attached reproduction context could not be accepted. Turn off reproduction context and try again.',
    'widget.serviceUnavailable':
        'The feedback service is temporarily unavailable. Your message is still here. Try again in a moment.',
    'widget.networkError': 'Could not reach the feedback service. Check your connection and try again.',
    'widget.verificationFailed': 'Verification could not be completed. Your message is still here. Try again.',
    'widget.timedOut': 'The submission timed out. Please try again.',
    'widget.success': 'Feedback received.',
    'widget.confirmationDescription': 'Thank you for sharing your feedback. The team will review your message.',
    'widget.sendAnother': 'Send another message',
    'widget.closePanel': 'Close',
} as const;

export type WidgetTranslationKey = keyof typeof en;

const es: Record<WidgetTranslationKey, string> = {
    'category.bug': 'Error',
    'category.feature': 'Idea o mejora',
    'category.question': 'Pregunta',
    'category.praise': 'Elogio',
    'error.feedbackMessage': 'Escribe un mensaje de 2.000 caracteres o menos.',
    'error.feedbackEmail': 'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    'error.feedbackCategory': 'Elige una categoría de comentarios válida.',
    'widget.title': 'Compartir comentarios',
    'widget.close': 'Cerrar comentarios',
    'widget.description': 'Cuéntanos qué mejoraría tu experiencia.',
    'widget.openAllowed': 'Abre este widget desde un sitio web autorizado para enviar comentarios.',
    'widget.categoryLabel': 'Categoría',
    'widget.categoryPlaceholder': 'Elige una categoría',
    'widget.messageLabel': 'Mensaje',
    'widget.messagePlaceholder': '¿Qué deberíamos saber?',
    'widget.emailLabel': 'Correo electrónico (opcional)',
    'widget.emailPlaceholder': 'tu@ejemplo.com',
    'widget.replyConsent': 'Quiero recibir una respuesta por correo electrónico.',
    'widget.replyConsentDescription':
        'Para solicitar una respuesta, escribe tu correo. Puedes enviar comentarios sin ese dato.',
    'widget.contextInclude': 'Incluir contexto de reproducción',
    'widget.contextDescription':
        'Solo lo leemos si eliges incluirlo. Mostramos una ruta segura, la versión configurada y el tamaño aproximado de la ventana. Nunca recopilamos cookies, almacenamiento del navegador, consola ni contenido de la página.',
    'widget.contextLoading': 'Cargando vista previa del contexto…',
    'widget.contextUnavailable': 'El contexto no está disponible. Desactiva esta opción para enviar el reporte sin él.',
    'widget.contextPreview': 'Vista previa del contexto',
    'widget.contextPagePath': 'Ruta de la página',
    'widget.contextPathOmitted': 'Omitida porque esta ruta tiene segmentos dinámicos.',
    'widget.contextAppVersion': 'Versión de la aplicación',
    'widget.contextViewport': 'Tamaño aproximado de la ventana',
    'widget.replyEmailRequired': 'Escribe tu correo electrónico para solicitar una respuesta.',
    'widget.submitFailed': 'No se pudo enviar',
    'widget.verificationFailed': 'No se pudo completar la verificación. Tu mensaje sigue aquí. Inténtalo de nuevo.',
    'widget.sending': 'Enviando…',
    'widget.send': 'Enviar comentario',
    'widget.messageRequired': 'Escribe un mensaje.',
    'widget.messageTooLong': 'El mensaje no puede superar los 2.000 caracteres.',
    'widget.emailTooLong': 'El correo electrónico no puede superar los 254 caracteres.',
    'widget.characters': 'caracteres',
    'widget.requestFailed': 'No se pudo enviar el mensaje. Inténtalo de nuevo.',
    'widget.rateLimited': 'Alcanzaste el límite de 5 envíos por minuto. Espera un minuto e inténtalo de nuevo.',
    'widget.originNotAllowed':
        'Este sitio web no está autorizado para enviar comentarios aquí. Contacta al propietario del sitio si el problema continúa.',
    'widget.reproductionContextFailed':
        'No se pudo aceptar el contexto de reproducción adjunto. Desactiva el contexto de reproducción e inténtalo de nuevo.',
    'widget.serviceUnavailable':
        'El servicio de comentarios no está disponible temporalmente. Tu mensaje sigue aquí. Inténtalo de nuevo en un momento.',
    'widget.networkError':
        'No se pudo conectar con el servicio de comentarios. Revisa tu conexión e inténtalo de nuevo.',
    'widget.timedOut': 'Se agotó el tiempo de envío. Inténtalo de nuevo.',
    'widget.success': 'Recibimos tus comentarios.',
    'widget.confirmationDescription': 'Gracias por compartir tus comentarios. El equipo revisará tu mensaje.',
    'widget.sendAnother': 'Enviar otro mensaje',
    'widget.closePanel': 'Cerrar',
};

const catalogs: Record<Locale, Record<WidgetTranslationKey, string>> = { en, es };

export type WidgetFieldError = 'feedbackMessage' | 'feedbackEmail' | 'feedbackCategory';

const fieldErrorKeys: Record<WidgetFieldError, WidgetTranslationKey> = {
    feedbackMessage: 'error.feedbackMessage',
    feedbackEmail: 'error.feedbackEmail',
    feedbackCategory: 'error.feedbackCategory',
};

export const currentLocale = ref<Locale>('en');

export function normalizeLocale(value: string | null | undefined): Locale {
    const language = value?.toLowerCase().split(/[-_]/, 1)[0];
    return language === 'es' ? 'es' : 'en';
}

export function setLocale(next: Locale, _persist = false): void {
    currentLocale.value = next;

    if (typeof document !== 'undefined') {
        document.documentElement.lang = next;
    }
}

export function t(key: WidgetTranslationKey, locale: Locale = currentLocale.value): string {
    return catalogs[locale][key];
}

export const translate = t;

export function translateFieldError(field: WidgetFieldError, locale: Locale = currentLocale.value): string {
    return catalogs[locale][fieldErrorKeys[field]];
}
