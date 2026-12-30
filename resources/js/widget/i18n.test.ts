import assert from 'node:assert/strict';
import test from 'node:test';
import {
    currentLocale,
    formatDate,
    initializeLocale,
    normalizeLocale,
    readSavedLocale,
    setLocale,
    translate,
    translateFieldError,
} from '../i18n.ts';

void test('starts with English selected', () => {
    assert.equal(currentLocale.value, 'en');
});

void test('normalizes supported regional locales and falls back to English', () => {
    assert.equal(normalizeLocale('es-MX'), 'es');
    assert.equal(normalizeLocale('en-GB'), 'en');
    assert.equal(normalizeLocale('fr-FR'), 'en');
    assert.equal(normalizeLocale(null), 'en');
});

void test('reads only exact saved locales and handles unavailable storage', () => {
    assert.equal(readSavedLocale({ getItem: () => 'es' }, []), 'es');
    assert.equal(readSavedLocale({ getItem: () => 'en' }, []), 'en');
    assert.equal(readSavedLocale({ getItem: () => 'es-MX' }, []), 'en');
    assert.equal(readSavedLocale({ getItem: () => null }, []), 'en');
    assert.equal(
        readSavedLocale(
            {
                getItem: () => {
                    throw new Error('blocked');
                },
            },
            [],
        ),
        'en',
    );
    assert.equal(readSavedLocale(undefined, []), 'en');
});

void test('prefers a saved locale, then the first supported browser language', () => {
    const spanishBrowser = ['fr-FR', 'es-MX', 'en-US'];

    assert.equal(readSavedLocale({ getItem: () => 'en' }, spanishBrowser), 'en');
    assert.equal(readSavedLocale({ getItem: () => 'es' }, ['en-US']), 'es');
    assert.equal(readSavedLocale({ getItem: () => null }, spanishBrowser), 'es');
    assert.equal(readSavedLocale({ getItem: () => 'invalid' }, spanishBrowser), 'es');
    assert.equal(readSavedLocale({ getItem: () => null }, ['fr-FR']), 'en');
    assert.equal(
        readSavedLocale(
            {
                getItem: () => {
                    throw new Error('blocked');
                },
            },
            ['es-ES'],
        ),
        'es',
    );
});

void test('initializes and persists the resolved locale', () => {
    const values = new Map<string, string>();
    const storage = {
        getItem: (key: string) => values.get(key) ?? null,
        setItem: (key: string, value: string) => values.set(key, value),
    };

    assert.equal(initializeLocale(storage, ['fr-FR', 'es-MX']), 'es');
    assert.equal(values.get('feedback.locale'), 'es');
    assert.equal(currentLocale.value, 'es');

    values.set('feedback.locale', 'en');
    assert.equal(initializeLocale(storage, ['es-ES']), 'en');
    assert.equal(values.get('feedback.locale'), 'en');
    setLocale('en', false);
});

void test('returns localized navigation and field-error messages', () => {
    assert.equal(translate('nav.inbox', 'en'), 'Inbox');
    assert.equal(translate('nav.inbox', 'es'), 'Bandeja de entrada');
    assert.equal(translateFieldError('feedbackEmail', 'en'), 'Check the email address and try again.');
    assert.equal(
        translateFieldError('feedbackEmail', 'es'),
        'Revisa la dirección de correo electrónico e inténtalo de nuevo.',
    );
});

void test('returns the webhook endpoint help and validation messages in both locales', () => {
    assert.equal(
        translate('projectShow.webhookEndpointHelp', 'en'),
        'Use a DNS hostname with HTTPS on port 443. Do not include credentials, a query, or a fragment.',
    );
    assert.equal(
        translate('projectShow.webhookEndpointHelp', 'es'),
        'Usa un nombre de host DNS con HTTPS en el puerto 443. No incluyas credenciales, parámetros ni fragmentos.',
    );
    assert.equal(
        translateFieldError('webhookEndpoint', 'en'),
        'Enter an HTTPS endpoint on port 443 that uses a DNS hostname and has no credentials, query, or fragment.',
    );
    assert.equal(
        translateFieldError('webhookEndpoint', 'es'),
        'Escribe un endpoint HTTPS en el puerto 443 que use un nombre de host DNS y no tenga credenciales, parámetros ni fragmentos.',
    );
});

void test('returns localized owner onboarding messages', () => {
    assert.equal(translate('auth.welcome', 'en'), 'Sign in to Margindrop');
    assert.equal(translate('auth.welcome', 'es'), 'Accede a Margindrop');
    assert.equal(translate('projects.originLabel', 'en'), 'Website origin');
    assert.equal(translate('projects.originLabel', 'es'), 'Origen del sitio web');
    assert.equal(translate('projectShow.setupTitle', 'en'), 'Set up the feedback widget');
    assert.equal(translate('projectShow.setupTitle', 'es'), 'Configura el widget de comentarios');
    assert.equal(translate('projectShow.statusRefreshFailed', 'en'), 'Could not refresh the status. Try again.');
    assert.equal(
        translate('projectShow.statusRefreshFailed', 'es'),
        'No se pudo actualizar el estado. Inténtalo de nuevo.',
    );
});

void test('returns localized feedback category labels and errors', () => {
    assert.equal(translate('category.bug', 'en'), 'Bug');
    assert.equal(translate('category.feature', 'es'), 'Idea o mejora');
    assert.equal(translate('category.uncategorized', 'en'), 'Uncategorized');
    assert.equal(translate('error.feedbackCategory', 'es'), 'Elige una categoría de comentarios válida.');
    assert.equal(translateFieldError('feedbackCategory', 'en'), 'Choose a valid feedback category.');
});

void test('returns localized accessible theme action labels', () => {
    assert.equal(translate('theme.toggle', 'en'), 'Toggle theme');
    assert.equal(translate('theme.toggle', 'es'), 'Cambiar tema');
});

void test('formats dates with the requested locale', () => {
    const value = '2026-12-10T12:30:45.000Z';
    const options: Intl.DateTimeFormatOptions = {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
        second: '2-digit',
    };

    assert.equal(formatDate(value, 'es'), new Intl.DateTimeFormat('es', options).format(new Date(value)));
    assert.equal(formatDate(value, 'en'), new Intl.DateTimeFormat('en', options).format(new Date(value)));
});

void test('updates the active locale and persists only when requested', () => {
    const stored: string[] = [];

    setLocale('es', true, { getItem: () => null, setItem: (_key, value) => stored.push(value) });
    assert.equal(currentLocale.value, 'es');
    assert.deepEqual(stored, ['es']);

    setLocale('en', false, { getItem: () => null, setItem: (_key, value) => stored.push(value) });
    assert.equal(currentLocale.value, 'en');
    assert.deepEqual(stored, ['es']);
});

void test('updates the document language when the active locale changes', () => {
    const originalDocument = Object.getOwnPropertyDescriptor(globalThis, 'document');
    const root = { lang: 'en' };
    Object.defineProperty(globalThis, 'document', {
        configurable: true,
        value: { documentElement: root },
    });

    try {
        setLocale('es', false);
        assert.equal(root.lang, 'es');
    } finally {
        if (originalDocument) {
            Object.defineProperty(globalThis, 'document', originalDocument);
        } else {
            Reflect.deleteProperty(globalThis, 'document');
        }
        setLocale('en', false);
    }
});

test('keeps invitation titles and states localized in both supported languages', () => {
    assert.equal(translate('invitations.acceptTitle', 'en'), 'Join a workspace');
    assert.equal(translate('invitations.acceptTitle', 'es'), 'Únete a un espacio');
    assert.equal(translate('invitations.stateRevoked', 'en'), 'Revoked');
    assert.equal(translate('invitations.stateRevoked', 'es'), 'Revocada');
});

test('localizes the invitation destination and waitlist filters', () => {
    assert.equal(translate('invitations.destination', 'en'), 'Destination workspace');
    assert.equal(translate('invitations.destination', 'es'), 'Espacio de destino');
    assert.equal(translate('waitlist.filterByState', 'en'), 'Filter requests by status');
    assert.equal(translate('waitlist.allStates', 'es'), 'Todos');
    assert.equal(translate('waitlist.noStateMatches', 'en'), 'No requests in this state.');
});

test('keeps waitlist actions and queued notices localized', () => {
    assert.equal(translate('waitlist.workspace', 'en'), 'Destination workspace');
    assert.equal(translate('waitlist.workspace', 'es'), 'Espacio de destino');
    assert.equal(translate('waitlist.queuedNotice', 'en'), 'Invitation queued.');
    assert.equal(translate('waitlist.queuedNotice', 'es'), 'Invitación puesta en cola.');
});

test('localizes structured widget errors, character counter, and confirmation actions in both languages', () => {
    assert.equal(translate('widget.success', 'en'), 'Feedback received.');
    assert.equal(translate('widget.success', 'es'), 'Recibimos tus comentarios.');
    assert.equal(translate('widget.sendAnother', 'en'), 'Send another message');
    assert.equal(translate('widget.sendAnother', 'es'), 'Enviar otro mensaje');
    assert.equal(translate('widget.closePanel', 'en'), 'Close');
    assert.equal(translate('widget.closePanel', 'es'), 'Cerrar');
    assert.equal(translate('widget.characters', 'en'), 'characters');
    assert.equal(translate('widget.characters', 'es'), 'caracteres');
    assert.notEqual(translate('widget.rateLimited', 'en'), translate('widget.rateLimited', 'es'));
    assert.notEqual(translate('widget.originNotAllowed', 'en'), translate('widget.originNotAllowed', 'es'));
    assert.notEqual(
        translate('widget.reproductionContextFailed', 'en'),
        translate('widget.reproductionContextFailed', 'es'),
    );
    assert.notEqual(translate('widget.serviceUnavailable', 'en'), translate('widget.serviceUnavailable', 'es'));
    assert.notEqual(translate('widget.networkError', 'en'), translate('widget.networkError', 'es'));
});
