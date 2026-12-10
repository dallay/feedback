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

interface FakeElement {
    tagName: string;
    style: Record<string, string>;
    attributes: Map<string, string>;
    textContent: string;
    src: string;
    title: string;
    hidden: boolean;
    contentWindow: {
        messages: FakeMessage[];
        postMessage(data: unknown, targetOrigin: string): void;
    };
    children: FakeElement[];
    listeners: Map<string, (event: unknown) => void>;
    appendChild(child: FakeElement): void;
    addEventListener(type: string, listener: (event: unknown) => void): void;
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
    };

    return element;
}

interface LoaderOptions {
    locale?: string;
    languages?: string[];
    language?: string;
}

function startLoader(fetcher: (...args: unknown[]) => Promise<unknown>, options: LoaderOptions = {}) {
    const elements: FakeElement[] = [];
    const windowListeners = new Map<string, (event: unknown) => void>();
    const document = {
        currentScript: {
            src: `${applicationOrigin}/feedback-loader.js`,
            dataset: { projectId: '42', locale: options.locale },
        },
        createElement,
        body: {
            appendChild(element: FakeElement) {
                elements.push(element);
            },
        },
    };
    const window = {
        addEventListener(type: string, listener: (event: unknown) => void) {
            windowListeners.set(type, listener);
        },
    };

    const navigator = {
        languages: options.languages ?? ['en-US'],
        language: options.language ?? 'en-US',
    };

    runInNewContext(source, { document, fetch: fetcher, navigator, URL, window });

    const container = elements[0];
    const iframe = container?.children[0];
    const button = container?.children[1];

    return {
        button,
        iframe,
        onMessage: windowListeners.get('message'),
    };
}

test('initializes the iframe only at the application origin', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.iframe;
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);

    iframe.listeners.get('load')?.(undefined);

    assert.equal(iframe.contentWindow.messages.length, 1);
    assert.equal(JSON.stringify(iframe.contentWindow.messages[0]?.data), JSON.stringify({ type: 'feedback:init' }));
    assert.equal(iframe.contentWindow.messages[0]?.targetOrigin, applicationOrigin);
});

test('uses the first supported browser language for loader labels and iframe URL', () => {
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

test('uses exact locale overrides and falls back to browser preferences for invalid overrides', () => {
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

test('selects English when it is the first supported browser preference', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'en-GB', 'es-MX'],
    });

    assert.equal(loader.iframe?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(loader.button?.textContent, 'Share feedback');
});

test('falls back to English when browser preferences do not support English or Spanish', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'de-DE'],
        language: 'ja-JP',
    });

    assert.equal(loader.iframe?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(loader.button?.textContent, 'Share feedback');
});

test('keeps the feedback panel hidden until opened and hides it again when closed', () => {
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

test('submits only a message from the app iframe through the host page', async () => {
    const requests: { input: unknown; init: unknown }[] = [];
    const loader = startLoader(async (input, init) => {
        requests.push({ input, init });
        return { ok: true, json: async () => ({}) };
    });

    assert.equal(typeof loader.onMessage, 'function');
    const iframe = loader.iframe;
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Please add dark mode.', email: 'person@example.com' },
    });

    assert.equal(requests.length, 1);
    assert.equal(requests[0]?.input, `${applicationOrigin}/api/feedback/42`);
    assert.deepEqual(JSON.parse(JSON.stringify(requests[0]?.init)), {
        method: 'POST',
        mode: 'cors',
        credentials: 'omit',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ message: 'Please add dark mode.', email: 'person@example.com' }),
    });
    assert.deepEqual(JSON.parse(JSON.stringify(iframe.contentWindow.messages[0])), {
        data: { type: 'feedback:response', ok: true, errors: null, message: null },
        targetOrigin: applicationOrigin,
    });
});

test('ignores messages from a different source or origin', async () => {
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

test('ignores malformed and oversized messages', async () => {
    let requestCount = 0;
    const loader = startLoader(async () => {
        requestCount += 1;
        return { ok: true, json: async () => ({}) };
    });

    await loader.onMessage?.({ source: loader.iframe?.contentWindow, origin: applicationOrigin, data: null });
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