import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const applicationOrigin = 'https://feedback.example';
const source = readFileSync(new URL('../../../public/feedback-loader.js', import.meta.url), 'utf8');

interface FakeMessage {
    data: unknown;
    targetOrigin: string;
}

interface FetchOptions {
    body?: string;
}

interface FakeElement {
    tagName: string;
    style: Record<string, string>;
    attributes: Map<string, string>;
    textContent: string;
    src: string;
    title: string;
    hidden: boolean;
    focusCount: number;
    contentWindow: {
        messages: FakeMessage[];
        postMessage(data: unknown, targetOrigin: string): void;
    };
    children: FakeElement[];
    listeners: Map<string, (event: unknown) => void>;

    appendChild(child: FakeElement): void;

    addEventListener(type: string, listener: (event: unknown) => void): void;

    focus(): void;

    setAttribute(name: string, value: string): void;
}

function createElement(tagName: string): FakeElement {
    const element: FakeElement = {
        tagName,
        style: {},
        textContent: '',
        src: '',
        title: '',
        hidden: false,
        focusCount: 0,
        contentWindow: {
            messages: [],
            postMessage(data, targetOrigin) {
                element.contentWindow.messages.push({ data, targetOrigin });
            },
        },
        children: [],
        attributes: new Map(),
        listeners: new Map(),
        appendChild(child) {
            element.children.push(child);
        },
        addEventListener(type, listener) {
            element.listeners.set(type, listener);
        },
        setAttribute(name, value) {
            element.attributes.set(name, value);
        },
        focus() {
            element.focusCount += 1;
        },
    };

    return element;
}

interface LoaderOptions {
    locale?: string;
    composer?: string;
    languages?: string[];
    language?: string;
    pagePath?: string;
    routeTemplate?: string;
    appVersion?: string;
    viewportWidth?: number;
    viewportHeight?: number;
}

function startLoader(fetcher: (...args: unknown[]) => Promise<unknown>, options: LoaderOptions = {}) {
    const elements: FakeElement[] = [];
    const headElements: FakeElement[] = [];
    const windowListeners = new Map<string, (event: unknown) => void | Promise<void>>();
    const document = {
        currentScript: {
            src: `${applicationOrigin}/feedback-loader.js`,
            dataset: {
                projectId: '42',
                locale: options.locale,
                composer: options.composer,
                routeTemplate: options.routeTemplate,
                appVersion: options.appVersion,
            },
        },
        createElement,
        head: {
            appendChild(element: FakeElement) {
                headElements.push(element);
            },
        },
        body: {
            appendChild(element: FakeElement) {
                elements.push(element);
            },
        },
    };
    const window = {
        location: {
            pathname: options.pagePath ?? '/projects/123',
            search: '?secret=private',
            hash: '#section',
            href: `https://customer.example${options.pagePath ?? '/projects/123'}?secret=private#section`,
        },
        innerWidth: options.viewportWidth ?? 1365,
        innerHeight: options.viewportHeight ?? 768,
        addEventListener(type: string, listener: (event: unknown) => Promise<void>) {
            windowListeners.set(type, listener);
        },
        removeEventListener(type: string, listener: (event: unknown) => Promise<void>) {
            if (windowListeners.get(type) === listener) {
                windowListeners.delete(type);
            }
        },
    };

    const navigator = {
        languages: options.languages ?? ['en-US'],
        language: options.language ?? 'en-US',
    };

    runInNewContext(source, { document, fetch: fetcher, navigator, URL, window });

    const container = elements[0];
    const button = container?.children[0];
    const iframe = container?.children[1];

    return {
        container,
        button,
        iframe,
        headElements,
        onMessage: windowListeners.get('message'),
        onOpen: windowListeners.get('margindrop:open'),
        getKeydownListener: () => windowListeners.get('keydown'),
    };
}

function createAppearanceContext() {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const { container, iframe, button } = loader;
    assert.ok(container);
    assert.ok(iframe);
    assert.ok(button);

    return { loader, container, iframe, button };
}

function createWidgetContext() {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const { iframe, button } = loader;
    assert.ok(iframe);
    assert.ok(button);

    return { loader, iframe, button };
}

async function applyAppearance(loader: ReturnType<typeof startLoader>, appearance: Record<string, unknown>) {
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:appearance', appearance },
    });
}

async function requestContext(
    loader: ReturnType<typeof startLoader>,
    source: FakeElement['contentWindow'],
    origin = applicationOrigin,
): Promise<unknown> {
    await loader.onMessage?.({
        source,
        origin,
        data: { type: 'feedback:context-request' },
    });

    return source.messages.at(-1)?.data;
}

void test('initializes the iframe only at the application origin', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);

    iframe.listeners.get('load')?.(undefined);

    assert.equal(iframe.contentWindow.messages.length, 1);
    assert.equal(JSON.stringify(iframe.contentWindow.messages[0]?.data), JSON.stringify({ type: 'feedback:init' }));
    assert.equal(iframe.contentWindow.messages[0]?.targetOrigin, applicationOrigin);
});

void test('forwards only the exact roomy composer opt-in at load and ready', async () => {
    for (const composer of ['roomy', 'invalid']) {
        const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), { composer });
        const iframe = loader.iframe;
        assert.ok(iframe);
        iframe.listeners.get('load')?.(undefined);
        await loader.onMessage?.({
            source: iframe.contentWindow,
            origin: applicationOrigin,
            data: { type: 'feedback:ready' },
        });

        const expected =
            composer === 'roomy' ? { type: 'feedback:init', composer: 'roomy' } : { type: 'feedback:init' };
        assert.equal(iframe.contentWindow.messages.length, 2);
        for (const message of iframe.contentWindow.messages) {
            assert.equal(JSON.stringify(message.data), JSON.stringify(expected));
            assert.equal(message.targetOrigin, applicationOrigin);
        }
    }
});

void test('delegates WebMCP tools to the iframe without changing its sandbox', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);

    assert.equal(iframe.attributes.get('allow'), 'tools');
    assert.equal(iframe.attributes.get('sandbox'), 'allow-forms allow-scripts allow-same-origin');
});

void test('records widget presence only after the iframe is ready', async () => {
    const requests: unknown[][] = [];
    const loader = startLoader(async (...args) => {
        requests.push(args);
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });

    assert.equal(requests.length, 1);
    assert.equal(requests[0]?.[0], `${applicationOrigin}/api/widget-presence/42`);
    const options = requests[0]?.[1] as Record<string, unknown>;
    assert.equal(options.method, 'POST');
    assert.equal(options.credentials, 'omit');
    assert.equal(options.body, undefined);
});

void test('forwards explicit reply consent to the feedback API', async () => {
    const requests: unknown[][] = [];
    const loader = startLoader(async (...args) => {
        requests.push(args);
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Please reply.',
            email: 'visitor@example.com',
            category: 'question',
            replyConsent: true,
        },
    });

    const request = requests[0];
    assert.ok(request);
    const options = request[1] as FetchOptions;
    assert.equal(
        options.body,
        JSON.stringify({
            message: 'Please reply.',
            email: 'visitor@example.com',
            category: 'question',
            reply_consent: true,
        }),
    );
});

void test('initializes the iframe when the widget announces it is ready', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });

    assert.equal(iframe.contentWindow.messages.length, 1);
    assert.equal(JSON.stringify(iframe.contentWindow.messages[0]?.data), JSON.stringify({ type: 'feedback:init' }));
    assert.equal(iframe.contentWindow.messages[0]?.targetOrigin, applicationOrigin);
});

void test('ignores widget-ready messages from a different iframe or origin', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: createElement('iframe').contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: 'https://other.example',
        data: { type: 'feedback:ready' },
    });

    assert.equal(iframe.contentWindow.messages.length, 0);
});

void test('uses the first supported browser language for loader labels and iframe URL', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'es-MX', 'en-US'],
    });
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);

    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=es`);
    assert.equal(iframe.title, 'Compartir comentarios');
    assert.equal(button.textContent, 'Compartir comentarios');

    button.listeners.get('click')?.(undefined);
    assert.equal(button.textContent, 'Cerrar comentarios');
});

void test('uses exact locale overrides and falls back to browser preferences for invalid overrides', () => {
    const spanishPreference = ['es-ES'];
    const forcedEnglish = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        locale: 'en',
        languages: spanishPreference,
    });
    const forcedSpanish = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        locale: 'es',
        languages: ['en-GB'],
    });
    const invalidOverride = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        locale: 'fr',
        languages: spanishPreference,
    });

    assert.equal(forcedEnglish.iframe?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(forcedEnglish.button?.textContent, 'Share feedback');
    assert.equal(forcedSpanish.iframe?.src, `${applicationOrigin}/embed/42?locale=es`);
    assert.equal(forcedSpanish.button?.textContent, 'Compartir comentarios');
    assert.equal(invalidOverride.iframe?.src, `${applicationOrigin}/embed/42?locale=es`);
    assert.equal(invalidOverride.button?.textContent, 'Compartir comentarios');
});

void test('selects English when it is the first supported browser preference', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'en-GB', 'es-MX'],
    });

    assert.equal(loader.iframe?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(loader.button?.textContent, 'Share feedback');
});

void test('falls back to English when browser preferences do not support English or Spanish', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'de-DE'],
        language: 'ja-JP',
    });

    assert.equal(loader.iframe?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(loader.button?.textContent, 'Share feedback');
});

void test('keeps the feedback panel hidden until opened and hides it again when closed', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);

    const isVisible = () => iframe.style.display === 'block' || (!iframe.hidden && iframe.style.display !== 'none');

    assert.equal(isVisible(), false);
    assert.equal(button.textContent, 'Share feedback');

    button.listeners.get('click')?.(undefined);
    assert.equal(isVisible(), true);
    assert.equal(button.textContent, 'Close feedback');

    button.listeners.get('click')?.(undefined);
    assert.equal(isVisible(), false);
    assert.equal(button.textContent, 'Share feedback');
});

void test('applies saved appearance from the expected iframe and application origin', async () => {
    const { loader, container, iframe, button } = createAppearanceContext();

    await applyAppearance(loader, {
        button_label_en: 'Tell us',
        button_label_es: 'Cuéntanos',
        button_background_color: '#112233',
        button_text_color: '#ffffff',
        button_radius: '8',
        button_position: 'top-left',
        panel_background_color: '#eeeeee',
        panel_text_color: '#101010',
        panel_accent_color: '#ff5500',
        panel_width: 420,
    });

    assert.equal(button.textContent, 'Tell us');
    assert.equal(button.style.background, '#112233');
    assert.equal(button.style.color, '#ffffff');
    assert.equal(button.style.borderRadius, '8px');
    assert.equal(container.style.top, '24px');
    assert.equal(container.style.left, '24px');
    assert.equal(container.style.right, 'auto');
    assert.equal(container.style.bottom, 'auto');
    assert.equal(container.style.display, 'flex');
    assert.equal(container.style.flexDirection, 'column');
    assert.equal(container.style.alignItems, 'flex-start');
    assert.equal(iframe.title, 'Tell us');
    assert.equal(iframe.style.background, '#eeeeee');
    assert.equal(iframe.style.width, 'min(420px, calc(100vw - 32px))');
});

void test('uses the localized loader label when the active appearance label is null', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), { locale: 'es' });
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:appearance',
            appearance: { button_label_en: 'Tell us', button_label_es: null },
        },
    });

    assert.equal(button.textContent, 'Compartir comentarios');
});

void test('ignores appearance messages from a different source or origin', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);
    const data = {
        type: 'feedback:appearance',
        appearance: { button_label_en: 'Changed', button_background_color: '#112233' },
    };

    await loader.onMessage?.({
        source: createElement('iframe').contentWindow,
        origin: applicationOrigin,
        data,
    });
    await loader.onMessage?.({ source: iframe.contentWindow, origin: 'https://other.example', data });

    assert.equal(button.textContent, 'Share feedback');
    assert.equal(button.style.background, '#18181b');
});

void test('rejects unsafe values and renders appearance labels as plain text', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:appearance',
            appearance: {
                button_label_en: '<b>literal</b>',
                button_label_es: null,
                button_background_color: 'url(https://attacker.example/a)',
                button_text_color: 'red',
                button_radius: 'calc(10px)',
                button_position: 'top;left:0',
                panel_background_color: 'url(https://attacker.example/b)',
                panel_text_color: null,
                panel_accent_color: null,
                panel_width: 999,
            },
        },
    });

    assert.equal(button.textContent, '<b>literal</b>');
    assert.equal(button.style.background, '#18181b');
    assert.equal(button.style.color, '#ffffff');
    assert.equal(button.style.borderRadius, '9999px');
    assert.equal(iframe.style.background, '#ffffff');
    assert.equal(iframe.style.width, 'min(380px, calc(100vw - 32px))');
});

void test('ignores each invalid style while applying the other valid appearance fields', async () => {
    const { loader, container, iframe, button } = createAppearanceContext();

    const initialAppearance = {
        button_label_en: 'Original label',
        button_label_es: null,
        button_background_color: '#112233',
        button_text_color: '#ffffff',
        button_radius: '8',
        button_position: 'top-left',
        panel_background_color: '#eeeeee',
        panel_text_color: null,
        panel_accent_color: null,
        panel_width: 420,
    };
    await applyAppearance(loader, initialAppearance);
    await applyAppearance(loader, {
        ...initialAppearance,
        button_label_en: 'Updated label',
        button_background_color: 'url(https://attacker.example/a)',
        button_text_color: '#eef6ff',
        button_radius: '30',
        button_position: 'center',
        panel_background_color: 'red',
        panel_width: 999,
    });

    assert.equal(button.textContent, 'Updated label');
    assert.equal(button.style.background, '#112233');
    assert.equal(button.style.color, '#eef6ff');
    assert.equal(button.style.borderRadius, '8px');
    assert.equal(container.style.top, '24px');
    assert.equal(container.style.left, '24px');
    assert.equal(iframe.style.background, '#eeeeee');
    assert.equal(iframe.style.width, 'min(420px, calc(100vw - 32px))');
});

void test('submits the selected category from the app iframe through the host page', async () => {
    const requests: { input: unknown; init: unknown }[] = [];
    const loader = startLoader(async (input, init) => {
        requests.push({ input, init });
        return { ok: true, status: 201, json: async () => ({}) };
    });

    assert.equal(typeof loader.onMessage, 'function');
    const iframe = loader.iframe;
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Please add dark mode.',
            email: 'person@example.com',
            category: 'feature',
        },
    });

    assert.equal(requests.length, 1);
    assert.equal(requests[0]?.input, `${applicationOrigin}/api/feedback/42`);
    assert.deepEqual(JSON.parse(JSON.stringify(requests[0]?.init)), {
        method: 'POST',
        mode: 'cors',
        credentials: 'omit',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
            message: 'Please add dark mode.',
            email: 'person@example.com',
            category: 'feature',
        }),
    });
    assert.deepEqual(JSON.parse(JSON.stringify(iframe.contentWindow.messages[0])), {
        data: {
            type: 'feedback:response',
            ok: true,
            status: 201,
            error: null,
            errors: null,
            message: null,
            networkError: false,
        },
        targetOrigin: applicationOrigin,
    });
});

void test('forwards HTTP status codes and body.error for 429, 403, 422, and 503 responses', async () => {
    const responses = [
        { ok: false, status: 429, json: async () => ({ error: 'Too many submissions.' }) },
        { ok: false, status: 403, json: async () => ({ error: 'Origin not allowed.' }) },
        {
            ok: false,
            status: 422,
            json: async () => ({ errors: { reproduction_context: ['Choose a safe reproduction context.'] } }),
        },
        { ok: false, status: 503, json: async () => ({ message: 'Service unavailable' }) },
    ];
    let index = 0;
    const loader = startLoader(async () => responses[index++]);
    const iframe = loader.iframe;
    assert.ok(iframe);

    for (let attempt = 0; attempt < responses.length; attempt += 1) {
        await loader.onMessage?.({
            source: iframe.contentWindow,
            origin: applicationOrigin,
            data: { type: 'feedback:submit', message: 'Check error forwarding.', category: 'bug' },
        });
    }

    assert.deepEqual(
        iframe.contentWindow.messages.map((entry) => JSON.parse(JSON.stringify(entry.data))),
        [
            {
                type: 'feedback:response',
                ok: false,
                status: 429,
                error: 'Too many submissions.',
                errors: null,
                message: null,
                networkError: false,
            },
            {
                type: 'feedback:response',
                ok: false,
                status: 403,
                error: 'Origin not allowed.',
                errors: null,
                message: null,
                networkError: false,
            },
            {
                type: 'feedback:response',
                ok: false,
                status: 422,
                error: null,
                errors: { reproduction_context: ['Choose a safe reproduction context.'] },
                message: null,
                networkError: false,
            },
            {
                type: 'feedback:response',
                ok: false,
                status: 503,
                error: null,
                errors: null,
                message: 'Service unavailable',
                networkError: false,
            },
        ],
    );
});

void test('forwards a structured networkError flag without hardcoded English text when fetch rejects', async () => {
    const loader = startLoader(async () => {
        throw new TypeError('Failed to fetch');
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Offline submission.', category: 'bug' },
    });

    assert.deepEqual(JSON.parse(JSON.stringify(iframe.contentWindow.messages[0])), {
        data: {
            type: 'feedback:response',
            ok: false,
            status: null,
            error: null,
            errors: null,
            message: null,
            networkError: true,
        },
        targetOrigin: applicationOrigin,
    });
});

void test('returns only sanitized context to a valid request from the app iframe', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        pagePath: '/account/123?token=private#settings',
        routeTemplate: '/account/:accountId/settings',
        appVersion: '2.4.1-beta.2',
        viewportWidth: 1365,
        viewportHeight: 768,
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    const response = await requestContext(loader, iframe.contentWindow);

    assert.deepEqual(JSON.parse(JSON.stringify(response)), {
        type: 'feedback:context',
        context: {
            page_path: '/account/:accountId/settings',
            app_version: '2.4.1-beta.2',
            viewport: { width: 1400, height: 800 },
        },
    });
});

void test('shares an explicitly configured static path without the query, fragment, or full page URL', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        pagePath: '/support/articles',
        routeTemplate: '/support/articles',
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    const response = (await requestContext(loader, iframe.contentWindow)) as { context?: unknown };
    assert.deepEqual(JSON.parse(JSON.stringify(response.context)), {
        page_path: '/support/articles',
        app_version: null,
        viewport: { width: 1400, height: 800 },
    });
    assert.doesNotMatch(JSON.stringify(response.context), /secret|customer\.example|#section/);
});

void test('keeps only viewport context when no route template is configured for a concrete path', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        pagePath: '/account/alice',
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    const response = await requestContext(loader, iframe.contentWindow);

    assert.deepEqual(JSON.parse(JSON.stringify(response)), {
        type: 'feedback:context',
        context: {
            page_path: null,
            app_version: null,
            viewport: { width: 1400, height: 800 },
        },
    });
});

void test('omits unsafe configured paths and invalid app versions from the context preview', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        pagePath: '/support/articles',
        routeTemplate: '/account/:id?token=private',
        appVersion: 'release candidate with private data',
    });
    const iframe = loader.iframe;
    assert.ok(iframe);

    const response = (await requestContext(loader, iframe.contentWindow)) as {
        context?: { page_path?: string | null; app_version?: string | null };
    };
    assert.equal(response.context?.page_path, null);
    assert.equal(response.context?.app_version, null);
});

void test('ignores context requests from another iframe or origin', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);

    await requestContext(loader, createElement('iframe').contentWindow);
    await requestContext(loader, iframe.contentWindow, 'https://other.example');

    assert.equal(iframe.contentWindow.messages.length, 0);
});

void test('forwards previewed context only with a bug report', async () => {
    const requests: { input: unknown; init: unknown }[] = [];
    const loader = startLoader(async (input, init) => {
        requests.push({ input, init });
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.iframe;
    assert.ok(iframe);
    const reproductionContext = {
        page_path: '/account/:accountId/settings',
        app_version: '2.4.1',
        viewport: { width: 1200, height: 800 },
    };

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'The account page fails to load.',
            category: 'bug',
            reproductionContext,
        },
    });

    const bugSubmission = requests[0];
    assert.ok(bugSubmission);
    assert.deepEqual(
        JSON.parse((bugSubmission.init as FetchOptions).body ?? '{}').reproduction_context,
        reproductionContext,
    );

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'A feature request.',
            category: 'feature',
            reproductionContext,
        },
    });

    assert.equal(requests.length, 2);
    const featureSubmission = requests[1];
    assert.ok(featureSubmission);
    assert.equal(
        Object.hasOwn(JSON.parse((featureSubmission.init as FetchOptions).body ?? '{}'), 'reproduction_context'),
        false,
    );
});

void test('keeps the feedback panel open after a successful submission', async () => {
    const { loader, iframe, button } = createWidgetContext();

    button.listeners.get('click')?.(undefined);
    assert.equal(iframe.hidden, false);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'A helpful comment.', category: 'praise' },
    });

    assert.equal(iframe.hidden, false);
    assert.equal(button.textContent, 'Close feedback');
    assert.equal(button.attributes.get('aria-expanded'), 'true');
});

void test('opens the widget from the landing page trigger event', () => {
    const { loader, iframe, button } = createWidgetContext();
    const trigger = {
        isConnected: true,
        focusCount: 0,
        focus() {
            this.focusCount += 1;
        },
    };
    loader.onOpen?.({ detail: { trigger } });

    assert.equal(iframe.hidden, false);
    assert.equal(iframe.focusCount, 1);
    assert.equal(button.textContent, 'Close feedback');
    assert.equal(button.attributes.get('aria-expanded'), 'true');
    assert.equal(JSON.stringify(iframe.contentWindow.messages.at(-1)?.data), JSON.stringify({ type: 'feedback:open' }));

    loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:close' },
    });

    assert.equal(iframe.hidden, true);
    assert.equal(trigger.focusCount, 1);
    assert.equal(button.focusCount, 0);
});

void test('closes on a valid widget close request and restores focus to the trigger', async () => {
    const { loader, iframe, button } = createWidgetContext();

    button.listeners.get('click')?.(undefined);
    assert.equal(iframe.hidden, false);

    await loader.onMessage?.({
        source: {},
        origin: applicationOrigin,
        data: { type: 'feedback:close' },
    });
    assert.equal(iframe.hidden, false);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:close' },
    });

    assert.equal(iframe.hidden, true);
    assert.equal(button.attributes.get('aria-expanded'), 'false');
    assert.equal(button.focusCount, 1);
});

void test('keeps the feedback panel open when a submission fails', async () => {
    const loader = startLoader(async () => ({ ok: false, json: async () => ({}) }));
    const iframe = loader.iframe;
    const button = loader.button;
    assert.ok(iframe);
    assert.ok(button);

    button.listeners.get('click')?.(undefined);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'A helpful comment.', category: 'praise' },
    });

    assert.equal(iframe.hidden, false);
    assert.equal(button.textContent, 'Close feedback');
    assert.equal(button.attributes.get('aria-expanded'), 'true');
});

void test('rejects unsupported categories without sending a request', async () => {
    let requestCount = 0;
    const loader = startLoader(async () => {
        requestCount += 1;
        return { ok: true, json: async () => ({}) };
    });

    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Please add dark mode.', category: 'unsupported' },
    });

    assert.equal(requestCount, 0);
});

void test('continues to submit valid messages from older iframes without a category', async () => {
    const requests: { init: unknown }[] = [];
    const loader = startLoader(async (_input, init) => {
        requests.push({ init });
        return { ok: true, json: async () => ({}) };
    });

    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Legacy message' },
    });

    assert.equal(requests.length, 1);
    assert.deepEqual(JSON.parse(JSON.stringify(requests[0]?.init)), {
        method: 'POST',
        mode: 'cors',
        credentials: 'omit',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ message: 'Legacy message' }),
    });
});

void test('ignores messages from a different source or origin', async () => {
    let requestCount = 0;
    const loader = startLoader(async () => {
        requestCount += 1;
        return { ok: true, json: async () => ({}) };
    });

    await loader.onMessage?.({
        source: createElement('iframe').contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Valid message' },
    });
    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: 'https://other.example',
        data: { type: 'feedback:submit', message: 'Valid message' },
    });

    assert.equal(requestCount, 0);
});

void test('ignores malformed and oversized messages', async () => {
    let requestCount = 0;
    const loader = startLoader(async () => {
        requestCount += 1;
        return { ok: true, json: async () => ({}) };
    });

    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: applicationOrigin,
        data: null,
    });
    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: '   ' },
    });
    await loader.onMessage?.({
        source: loader.iframe?.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'x'.repeat(2001) },
    });

    assert.equal(requestCount, 0);
});

void test('relays the Turnstile proof in the authorized iframe submission', async () => {
    const bodies: unknown[] = [];
    const loader = startLoader(async (_input, init) => {
        bodies.push(JSON.parse((init as { body: string }).body));
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.iframe;
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'A helpful comment.', turnstileToken: 'synthetic-proof' },
    });
    assert.deepEqual(bodies, [{ message: 'A helpful comment.', turnstile_token: 'synthetic-proof' }]);
});

void test('mounts the launcher button before the iframe and sets flexDirection for every corner', async () => {
    const { loader, container, button, iframe } = createAppearanceContext();

    assert.equal(container.children[0], button);
    assert.equal(container.children[1], iframe);
    assert.equal(container.style.flexDirection, 'column-reverse');

    const baseAppearance = {
        button_label_en: 'Share feedback',
        button_label_es: null,
        button_background_color: '#18181b',
        button_text_color: '#ffffff',
        button_radius: 'pill',
        panel_background_color: '#ffffff',
        panel_text_color: '#18181b',
        panel_accent_color: '#18181b',
        panel_width: 380,
    };

    for (const [position, expectedDirection, expectedAlign] of [
        ['bottom-right', 'column-reverse', 'flex-end'],
        ['bottom-left', 'column-reverse', 'flex-start'],
        ['top-right', 'column', 'flex-end'],
        ['top-left', 'column', 'flex-start'],
    ] as const) {
        await applyAppearance(loader, { ...baseAppearance, button_position: position });
        assert.equal(container.style.flexDirection, expectedDirection);
        assert.equal(container.style.alignItems, expectedAlign);
    }
});

void test('dismisses an open widget on host-window Escape and restores focus to lastTrigger', () => {
    const { loader, iframe, button } = createWidgetContext();
    const trigger = {
        isConnected: true,
        focusCount: 0,
        focus() {
            this.focusCount += 1;
        },
    };

    assert.equal(loader.getKeydownListener(), undefined);

    loader.onOpen?.({ detail: { trigger } });
    assert.equal(iframe.hidden, false);
    const keydown = loader.getKeydownListener();
    assert.equal(typeof keydown, 'function');

    // Non-Escape keys and already-prevented Escape events are ignored.
    keydown?.({ key: 'Enter', defaultPrevented: false, preventDefault() {} });
    assert.equal(iframe.hidden, false);
    keydown?.({ key: 'Escape', defaultPrevented: true, preventDefault() {} });
    assert.equal(iframe.hidden, false);

    let prevented = false;
    keydown?.({
        key: 'Escape',
        defaultPrevented: false,
        preventDefault() {
            prevented = true;
        },
    });

    assert.equal(prevented, true);
    assert.equal(iframe.hidden, true);
    assert.equal(button.attributes.get('aria-expanded'), 'false');
    assert.equal(trigger.focusCount, 1);
    assert.equal(loader.getKeydownListener(), undefined);
});

void test('injects a two-color focus-visible style rule and applies inline focus/blur fallback styling', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const button = loader.button;
    assert.ok(button);

    assert.equal(button.attributes.get('data-margindrop-launcher'), '');
    const style = loader.headElements.find((element) => element.tagName === 'style');
    assert.ok(style);
    assert.match(style.textContent, /button\[data-margindrop-launcher\]:focus-visible/);
    assert.match(style.textContent, /#ffffff/);
    assert.match(style.textContent, /#000000/);

    button.listeners.get('focus')?.(undefined);
    assert.equal(button.style.outline, '2px solid #000000');
    assert.equal(button.style.outlineOffset, '2px');
    assert.equal(button.style.boxShadow, '0 0 0 2px #ffffff, 0 0 0 4px #000000');

    button.listeners.get('blur')?.(undefined);
    assert.equal(button.style.outline, '');
    assert.equal(button.style.outlineOffset, '');
    assert.equal(button.style.boxShadow, '');
});

void test('falls back to a high-contrast button text color when tenant button colors fail 4.5:1', async () => {
    const { loader, button } = createAppearanceContext();

    const baseAppearance = {
        button_label_en: 'Share feedback',
        button_label_es: null,
        button_radius: 'pill',
        button_position: 'bottom-right',
        panel_background_color: '#ffffff',
        panel_text_color: '#18181b',
        panel_accent_color: '#18181b',
        panel_width: 380,
    };

    await applyAppearance(loader, {
        ...baseAppearance,
        button_background_color: '#ffffff',
        button_text_color: '#e5e5e5',
    });
    assert.equal(button.style.background, '#ffffff');
    assert.equal(button.style.color, '#000000');

    await applyAppearance(loader, {
        ...baseAppearance,
        button_background_color: '#112233',
        button_text_color: '#010203',
    });
    assert.equal(button.style.background, '#112233');
    assert.equal(button.style.color, '#ffffff');
});
