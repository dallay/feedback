import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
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
    method?: string;
    mode?: string;
    credentials?: string;
    cache?: string;
    keepalive?: boolean;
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
    parent: FakeElement | null;
    children: FakeElement[];
    listeners: Map<string, (event: unknown) => void>;

    appendChild(child: FakeElement): void;

    before(node: FakeElement): void;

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
        parent: null,
        children: [],
        attributes: new Map(),
        listeners: new Map(),
        appendChild(child) {
            child.parent = element;
            element.children.push(child);
        },
        before(node) {
            const parent = element.parent;
            if (!parent) {
                return;
            }
            node.parent = parent;
            const index = parent.children.indexOf(element);
            if (index === -1) {
                parent.children.push(node);
            } else {
                parent.children.splice(index, 0, node);
            }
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

interface FakeStorage {
    getItem(key: string): string | null;
    setItem(key: string, value: string): void;
}

function createMemoryStorage(): FakeStorage {
    const store = new Map<string, string>();
    return {
        getItem: (key) => store.get(key) ?? null,
        setItem: (key, value) => {
            store.set(key, value);
        },
    };
}

interface LoaderOptions {
    applicationOrigin?: string;
    locale?: string;
    composer?: string;
    languages?: string[];
    language?: string;
    pagePath?: string;
    routeTemplate?: string;
    appVersion?: string;
    viewportWidth?: number;
    viewportHeight?: number;
    sessionStorage?: FakeStorage;
    scriptSource?: string;
    now?: () => number;
    modelContext?: unknown;
    throwOnModelContext?: boolean;
}

async function flushMicrotasks() {
    for (let i = 0; i < 6; i += 1) {
        await Promise.resolve();
    }
}

function startLoader(fetcher: (...args: unknown[]) => Promise<unknown>, options: LoaderOptions = {}) {
    const loaderOrigin = options.applicationOrigin ?? applicationOrigin;
    const elements: FakeElement[] = [];
    const headElements: FakeElement[] = [];
    const idleCallbacks: Array<() => void> = [];
    const windowListeners = new Map<string, (event: unknown) => void | Promise<void>>();
    const sessionStorage = options.sessionStorage ?? createMemoryStorage();
    const document: Record<string, unknown> = {
        baseURI: 'https://customer.example/',
        currentScript: {
            src: `${loaderOrigin}/feedback-loader.js`,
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
    if (options.throwOnModelContext) {
        Object.defineProperty(document, 'modelContext', {
            get() {
                throw new Error('Blocked modelContext access');
            },
        });
    } else if (options.modelContext !== undefined) {
        document.modelContext = options.modelContext;
    }
    const window = {
        location: {
            pathname: options.pagePath ?? '/projects/123',
            search: '?secret=private',
            hash: '#section',
            href: `https://customer.example${options.pagePath ?? '/projects/123'}?secret=private#section`,
        },
        innerWidth: options.viewportWidth ?? 1365,
        innerHeight: options.viewportHeight ?? 768,
        sessionStorage,
        requestIdleCallback(callback: () => void) {
            idleCallbacks.push(callback);
        },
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

    const context: Record<string, unknown> = {
        Blob,
        FormData,
        document,
        fetch: fetcher,
        navigator,
        URL,
        window,
        setTimeout: (callback: () => void) => {
            idleCallbacks.push(callback);
        },
    };
    if (options.now) {
        context.Date = { now: options.now };
    }

    runInNewContext(options.scriptSource ?? source, context);

    const container = elements[0];
    const button = container?.children.find((child) => child.tagName === 'button');
    const getIframe = () => container?.children.find((child) => child.tagName === 'iframe');

    return {
        container,
        button,
        headElements,
        idleCallbacks,
        sessionStorage,
        get iframe() {
            return getIframe();
        },
        getIframe,
        open() {
            button?.listeners.get('click')?.(undefined);
            return getIframe();
        },
        flushIdle() {
            while (idleCallbacks.length > 0) {
                const next = idleCallbacks.shift();
                next?.();
            }
        },
        onMessage: windowListeners.get('message'),
        onOpen: windowListeners.get('margindrop:open'),
        getKeydownListener: () => windowListeners.get('keydown'),
    };
}

function createAppearanceContext() {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const { container, button } = loader;
    assert.ok(container);
    assert.ok(button);
    const iframe = loader.open();
    assert.ok(iframe);

    return { loader, container, iframe, button };
}

function createWidgetContext() {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const { button } = loader;
    assert.ok(button);

    return { loader, button };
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
    sourceWindow: FakeElement['contentWindow'],
    origin = applicationOrigin,
): Promise<unknown> {
    await loader.onMessage?.({
        source: sourceWindow,
        origin,
        data: { type: 'feedback:context-request' },
    });

    return sourceWindow.messages.at(-1)?.data;
}

void test('defers iframe creation and /embed fetch until user interaction or margindrop:open', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    assert.equal(loader.iframe, undefined);
    assert.ok(loader.button);
    assert.equal(loader.button.attributes.get('aria-expanded'), 'false');
    assert.equal(loader.button.attributes.get('aria-controls'), 'margindrop-widget-42');

    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(iframe.hidden, false);
    assert.equal(loader.container?.children[0], loader.button);
    assert.equal(loader.container?.children[1], iframe);
});

void test('preconnects to the application origin once on button hover or focus', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const preconnectLinks = () => loader.headElements.filter((element) => element.tagName === 'link');
    assert.equal(preconnectLinks().length, 0);

    loader.button?.listeners.get('pointerenter')?.(undefined);
    loader.button?.listeners.get('focus')?.(undefined);

    assert.equal(preconnectLinks().length, 1);
    assert.equal(preconnectLinks()[0]?.tagName, 'link');
    assert.equal(preconnectLinks()[0]?.attributes.get('rel'), 'preconnect');
    assert.equal(preconnectLinks()[0]?.attributes.get('href'), applicationOrigin);
});

void test('fetches and applies cached appearance config before mounting the iframe', async () => {
    const appearance = {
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
    };
    const requestedUrls: string[] = [];
    const loader = startLoader(async (url) => {
        requestedUrls.push(String(url));
        return { ok: true, json: async () => ({ appearance }) };
    });

    await new Promise((resolve) => setImmediate(resolve));

    assert.equal(loader.iframe, undefined);
    assert.deepEqual(requestedUrls, [`${applicationOrigin}/api/widget-config/42`]);
    assert.equal(loader.button?.textContent, 'Tell us');
    assert.equal(loader.button?.style.background, '#112233');
    assert.equal(loader.button?.style.color, '#ffffff');
    assert.equal(loader.button?.style.borderRadius, '8px');
    assert.equal(loader.container?.style.top, '24px');
    assert.equal(loader.container?.style.left, '24px');

    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.title, 'Tell us');
    assert.equal(iframe.style.background, '#eeeeee');
    assert.equal(iframe.style.width, 'min(420px, calc(100vw - 32px))');
});

void test('initializes the iframe only at the application origin when mounted', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);

    iframe.contentWindow.messages.length = 0;
    iframe.listeners.get('load')?.(undefined);

    assert.equal(iframe.contentWindow.messages.length, 2);
    assert.equal(JSON.stringify(iframe.contentWindow.messages[0]?.data), JSON.stringify({ type: 'feedback:init' }));
    assert.equal(iframe.contentWindow.messages[0]?.targetOrigin, applicationOrigin);
    assert.equal(JSON.stringify(iframe.contentWindow.messages[1]?.data), JSON.stringify({ type: 'feedback:open' }));
});

void test('forwards only the exact roomy composer opt-in at load and ready', async () => {
    for (const composer of ['roomy', 'invalid']) {
        const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), { composer });
        const iframe = loader.open();
        assert.ok(iframe);
        // Close before simulating load/ready so only feedback:init is emitted.
        loader.button?.listeners.get('click')?.(undefined);
        iframe.contentWindow.messages.length = 0;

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
    const iframe = loader.open();
    assert.ok(iframe);

    assert.equal(iframe.attributes.get('allow'), 'tools');
    assert.equal(iframe.attributes.get('sandbox'), 'allow-forms allow-scripts allow-same-origin');
});

void test('schedules widget presence during idle time and deduplicates across reloads within session TTL after 204', async () => {
    const presenceRequests: unknown[][] = [];
    const sharedStorage = createMemoryStorage();
    let currentTime = 1_000_000;

    const fetcher = async (...args: unknown[]) => {
        if (String(args[0]).includes('/api/widget-presence/')) {
            presenceRequests.push(args);
            return { ok: true, status: 204, json: async () => ({}) };
        }
        return { ok: true, status: 200, json: async () => ({}) };
    };

    const firstLoad = startLoader(fetcher, { sessionStorage: sharedStorage, now: () => currentTime });
    assert.equal(presenceRequests.length, 0, 'presence must wait for idle callback');
    assert.equal(firstLoad.idleCallbacks.length, 1);

    firstLoad.flushIdle();
    await flushMicrotasks();
    assert.equal(presenceRequests.length, 1);
    assert.equal(presenceRequests[0]?.[0], `${applicationOrigin}/api/widget-presence/42`);
    const options = presenceRequests[0]?.[1] as FetchOptions;
    assert.equal(options.method, 'POST');
    assert.equal(options.credentials, 'omit');
    assert.equal(options.body, undefined);
    assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), String(currentTime));

    // Subsequent open and feedback:ready on same page load do not fire another ping.
    const iframe = firstLoad.open();
    assert.ok(iframe);
    await firstLoad.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    await flushMicrotasks();
    assert.equal(presenceRequests.length, 1);

    // Reload within 30-minute TTL should not schedule or send another presence ping.
    currentTime += 5 * 60 * 1000;
    const secondLoad = startLoader(fetcher, { sessionStorage: sharedStorage, now: () => currentTime });
    secondLoad.flushIdle();
    await flushMicrotasks();
    assert.equal(presenceRequests.length, 1);

    // After 30-minute TTL expires, a new presence ping is allowed.
    currentTime += 31 * 60 * 1000;
    const thirdLoad = startLoader(fetcher, { sessionStorage: sharedStorage, now: () => currentTime });
    thirdLoad.flushIdle();
    await flushMicrotasks();
    assert.equal(presenceRequests.length, 2);
    assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), String(currentTime));
});

void test('does not mark presence recorded on 403, 429, or 5xx and enforces bounded retries per page load', async () => {
    for (const status of [403, 429, 500, 503]) {
        let presenceCount = 0;
        const sharedStorage = createMemoryStorage();
        const fetcher = async (url: unknown) => {
            if (String(url).includes('/api/widget-presence/')) {
                presenceCount += 1;
                return { ok: false, status, json: async () => ({}) };
            }
            return { ok: true, status: 200, json: async () => ({}) };
        };

        const loader = startLoader(fetcher, { sessionStorage: sharedStorage });

        // Attempt 1: idle callback
        loader.flushIdle();
        await flushMicrotasks();
        assert.equal(presenceCount, 1);
        assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), null);

        // Attempt 2: user opens widget
        const iframe = loader.open();
        assert.ok(iframe);
        await flushMicrotasks();
        assert.equal(presenceCount, 2);
        assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), null);

        // Attempt 3: widget announces ready
        await loader.onMessage?.({
            source: iframe.contentWindow,
            origin: applicationOrigin,
            data: { type: 'feedback:ready' },
        });
        await flushMicrotasks();
        assert.equal(presenceCount, 3);
        assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), null);

        // Attempt 4 on same page load must be capped (max 3 attempts per load).
        loader.button?.listeners.get('click')?.(undefined); // close
        loader.button?.listeners.get('click')?.(undefined); // open again
        await flushMicrotasks();
        assert.equal(presenceCount, 3);

        // A fresh reload starts a new bounded retry budget because storage was not marked.
        const reloaded = startLoader(fetcher, { sessionStorage: sharedStorage });
        reloaded.flushIdle();
        await flushMicrotasks();
        assert.equal(presenceCount, 4);
    }
});

async function assertPresenceRecoversOnOpen(
    fetcher: (...args: unknown[]) => Promise<unknown>,
    currentTime: number,
    readPresenceCount: () => number,
): Promise<{ loader: ReturnType<typeof startLoader>; iframe: FakeElement }> {
    const sharedStorage = createMemoryStorage();
    const loader = startLoader(fetcher, { sessionStorage: sharedStorage, now: () => currentTime });
    loader.flushIdle();
    await flushMicrotasks();
    assert.equal(readPresenceCount(), 1);
    assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), null);

    // Opening the widget retries presence and records storage once 204 succeeds.
    const iframe = loader.open();
    assert.ok(iframe);
    await flushMicrotasks();
    assert.equal(readPresenceCount(), 2);
    assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), String(currentTime));

    return { loader, iframe };
}

void test('retries presence after a network error and records storage once a retry returns 204', async () => {
    let presenceCount = 0;

    const fetcher = async (url: unknown) => {
        if (String(url).includes('/api/widget-presence/')) {
            presenceCount += 1;
            if (presenceCount === 1) {
                throw new TypeError('Failed to fetch');
            }
            return { ok: true, status: 204, json: async () => ({}) };
        }
        return { ok: true, status: 200, json: async () => ({}) };
    };

    const { loader, iframe } = await assertPresenceRecoversOnOpen(fetcher, 2_000_000, () => presenceCount);

    // Subsequent feedback:ready does not fire another ping.
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    await flushMicrotasks();
    assert.equal(presenceCount, 2);
});

void test('recovers from a synchronous fetch throw during presence and retries cleanly on widget open', async () => {
    let presenceCount = 0;

    const fetcher = (url: unknown) => {
        if (String(url).includes('/api/widget-presence/')) {
            presenceCount += 1;
            if (presenceCount === 1) {
                throw new TypeError('Synchronous fetch failure');
            }
            return Promise.resolve({ ok: true, status: 204, json: async () => ({}) });
        }
        return Promise.resolve({ ok: true, status: 200, json: async () => ({}) });
    };

    await assertPresenceRecoversOnOpen(fetcher, 2_500_000, () => presenceCount);
});

void test('deduplicates concurrent in-flight presence requests from idle, open, and feedback:ready', async () => {
    let presenceCount = 0;
    let resolvePresence!: (value: unknown) => void;
    const sharedStorage = createMemoryStorage();

    const fetcher = (url: unknown) => {
        if (String(url).includes('/api/widget-presence/')) {
            presenceCount += 1;
            return new Promise((resolve) => {
                resolvePresence = resolve;
            });
        }
        return Promise.resolve({ ok: true, status: 200, json: async () => ({}) });
    };

    const loader = startLoader(fetcher, { sessionStorage: sharedStorage });

    // Start first request via idle callback (remains in-flight).
    loader.flushIdle();
    assert.equal(presenceCount, 1);
    assert.equal(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`), null);

    // Concurrent open + feedback:ready while first request is still in-flight must not fire duplicate POSTs.
    const iframe = loader.open();
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    assert.equal(presenceCount, 1);

    resolvePresence({ ok: true, status: 204 });
    await flushMicrotasks();
    assert.ok(sharedStorage.getItem(`margindrop:presence:${applicationOrigin}:42`));
});

void test('keys presence sessionStorage by applicationOrigin and projectId so distinct origins do not collide', async () => {
    const originA = 'https://feedback-a.example';
    const originB = 'https://feedback-b.example';
    const presenceOrigins: string[] = [];
    const sharedStorage = createMemoryStorage();

    const fetcher = async (url: unknown) => {
        const target = String(url);
        if (target.includes('/api/widget-presence/')) {
            presenceOrigins.push(new URL(target).origin);
            return { ok: true, status: 204, json: async () => ({}) };
        }
        return { ok: true, status: 200, json: async () => ({}) };
    };

    const loaderA = startLoader(fetcher, { applicationOrigin: originA, sessionStorage: sharedStorage });
    loaderA.flushIdle();
    await flushMicrotasks();
    assert.deepEqual(presenceOrigins, [originA]);
    assert.ok(sharedStorage.getItem(`margindrop:presence:${originA}:42`));
    assert.equal(sharedStorage.getItem(`margindrop:presence:${originB}:42`), null);

    // Second installation on a different applicationOrigin with the same numeric projectId (42) still pings.
    const loaderB = startLoader(fetcher, { applicationOrigin: originB, sessionStorage: sharedStorage });
    loaderB.flushIdle();
    await flushMicrotasks();
    assert.deepEqual(presenceOrigins, [originA, originB]);
    assert.ok(sharedStorage.getItem(`margindrop:presence:${originB}:42`));
});

void test('forwards explicit reply consent to the feedback API', async () => {
    const requests: unknown[][] = [];
    const loader = startLoader(async (...args) => {
        if (String(args[0]).includes('/api/feedback/')) {
            requests.push(args);
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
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
    const iframe = loader.open();
    assert.ok(iframe);
    loader.button?.listeners.get('click')?.(undefined);
    iframe.contentWindow.messages.length = 0;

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
    const iframe = loader.open();
    assert.ok(iframe);
    iframe.contentWindow.messages.length = 0;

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
    const button = loader.button;
    assert.ok(button);
    assert.equal(button.textContent, 'Compartir comentarios');

    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=es`);
    assert.equal(iframe.title, 'Compartir comentarios');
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

    assert.equal(forcedEnglish.button?.textContent, 'Share feedback');
    assert.equal(forcedEnglish.open()?.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(forcedSpanish.button?.textContent, 'Compartir comentarios');
    assert.equal(forcedSpanish.open()?.src, `${applicationOrigin}/embed/42?locale=es`);
    assert.equal(invalidOverride.button?.textContent, 'Compartir comentarios');
    assert.equal(invalidOverride.open()?.src, `${applicationOrigin}/embed/42?locale=es`);
});

void test('selects English when it is the first supported browser preference', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'en-GB', 'es-MX'],
    });

    assert.equal(loader.button?.textContent, 'Share feedback');
    assert.equal(loader.open()?.src, `${applicationOrigin}/embed/42?locale=en`);
});

void test('falls back to English when browser preferences do not support English or Spanish', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        languages: ['fr-FR', 'de-DE'],
        language: 'ja-JP',
    });

    assert.equal(loader.button?.textContent, 'Share feedback');
    assert.equal(loader.open()?.src, `${applicationOrigin}/embed/42?locale=en`);
});

void test('keeps the feedback panel unmounted until opened and hides it again when closed', () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const button = loader.button;
    assert.ok(button);

    assert.equal(loader.iframe, undefined);
    assert.equal(button.textContent, 'Share feedback');

    button.listeners.get('click')?.(undefined);
    const iframe = loader.getIframe();
    assert.ok(iframe);
    const isVisible = () => iframe.style.display === 'block' || (!iframe.hidden && iframe.style.display !== 'none');
    assert.equal(isVisible(), true);
    assert.equal(button.textContent, 'Close feedback');

    button.listeners.get('click')?.(undefined);
    assert.equal(isVisible(), false);
    assert.equal(button.textContent, 'Share feedback');
});

void test('applies saved appearance from the expected iframe and application origin', async () => {
    const { loader, container, iframe, button } = createAppearanceContext();
    button.listeners.get('click')?.(undefined);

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
    const button = loader.button;
    assert.ok(button);
    const iframe = loader.open();
    assert.ok(iframe);
    button.listeners.get('click')?.(undefined);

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
    const button = loader.button;
    assert.ok(button);
    const iframe = loader.open();
    assert.ok(iframe);
    button.listeners.get('click')?.(undefined);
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
    const button = loader.button;
    assert.ok(button);
    const iframe = loader.open();
    assert.ok(iframe);
    button.listeners.get('click')?.(undefined);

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
    button.listeners.get('click')?.(undefined);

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
        if (String(input).includes('/api/feedback/')) {
            requests.push({ input, init });
            return { ok: true, status: 201, json: async () => ({}) };
        }
        return { ok: true, status: 200, json: async () => ({}) };
    });

    assert.equal(typeof loader.onMessage, 'function');
    const iframe = loader.open();
    assert.ok(iframe);
    iframe.contentWindow.messages.length = 0;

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
    const loader = startLoader(async (input) => {
        if (String(input).includes('/api/feedback/')) {
            return responses[index++];
        }
        return { ok: true, status: 204, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);
    iframe.contentWindow.messages.length = 0;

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
    const iframe = loader.open();
    assert.ok(iframe);
    iframe.contentWindow.messages.length = 0;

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
    const iframe = loader.open();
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
    const iframe = loader.open();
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
    const iframe = loader.open();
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
    const iframe = loader.open();
    assert.ok(iframe);

    const response = (await requestContext(loader, iframe.contentWindow)) as {
        context?: { page_path?: string | null; app_version?: string | null };
    };
    assert.equal(response.context?.page_path, null);
    assert.equal(response.context?.app_version, null);
});

void test('ignores context requests from another iframe or origin', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }));
    const iframe = loader.open();
    assert.ok(iframe);
    iframe.contentWindow.messages.length = 0;

    await requestContext(loader, createElement('iframe').contentWindow);
    await requestContext(loader, iframe.contentWindow, 'https://other.example');

    assert.equal(iframe.contentWindow.messages.length, 0);
});

void test('forwards previewed context only with a bug report', async () => {
    const requests: { input: unknown; init: unknown }[] = [];
    const loader = startLoader(async (input, init) => {
        if (String(input).includes('/api/feedback/')) {
            requests.push({ input, init });
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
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
    const { loader, button } = createWidgetContext();

    const iframe = loader.open();
    assert.ok(iframe);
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

void test('opens and lazily mounts the widget from the landing page trigger event', () => {
    const { loader, button } = createWidgetContext();
    assert.equal(loader.iframe, undefined);
    const trigger = {
        isConnected: true,
        focusCount: 0,
        focus() {
            this.focusCount += 1;
        },
    };
    loader.onOpen?.({ detail: { trigger } });

    const iframe = loader.getIframe();
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);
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
    const { loader, button } = createWidgetContext();

    const iframe = loader.open();
    assert.ok(iframe);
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
    const button = loader.button;
    assert.ok(button);

    const iframe = loader.open();
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'A helpful comment.', category: 'praise' },
    });

    assert.equal(iframe.hidden, false);
    assert.equal(button.textContent, 'Close feedback');
    assert.equal(button.attributes.get('aria-expanded'), 'true');
});

function startFeedbackRequestCounter() {
    let requestCount = 0;
    const loader = startLoader(async (url) => {
        if (String(url).includes('/api/feedback/')) {
            requestCount += 1;
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);
    return {
        loader,
        iframe,
        getRequestCount: () => requestCount,
    };
}

void test('rejects unsupported categories without sending a request', async () => {
    const { loader, iframe, getRequestCount } = startFeedbackRequestCounter();

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Please add dark mode.', category: 'unsupported' },
    });

    assert.equal(getRequestCount(), 0);
});

void test('continues to submit valid messages from older iframes without a category', async () => {
    const requests: { init: unknown }[] = [];
    const loader = startLoader(async (url, init) => {
        if (String(url).includes('/api/feedback/')) {
            requests.push({ init });
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);

    await loader.onMessage?.({
        source: iframe.contentWindow,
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
    const { loader, iframe, getRequestCount } = startFeedbackRequestCounter();

    await loader.onMessage?.({
        source: createElement('iframe').contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Valid message' },
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: 'https://other.example',
        data: { type: 'feedback:submit', message: 'Valid message' },
    });

    assert.equal(getRequestCount(), 0);
});

void test('ignores malformed and oversized messages', async () => {
    const { loader, iframe, getRequestCount } = startFeedbackRequestCounter();

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: null,
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: '   ' },
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'x'.repeat(2001) },
    });

    assert.equal(getRequestCount(), 0);
});

void test('relays the Turnstile proof in the authorized iframe submission', async () => {
    const bodies: unknown[] = [];
    const loader = startLoader(async (url, init) => {
        if (String(url).includes('/api/feedback/')) {
            bodies.push(JSON.parse((init as { body: string }).body));
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'A helpful comment.', turnstileToken: 'synthetic-proof' },
    });
    assert.deepEqual(bodies, [{ message: 'A helpful comment.', turnstile_token: 'synthetic-proof' }]);
});

void test('submits bug reports with an optional screenshot as multipart/form-data without setting Content-Type', async () => {
    const requests: { input: unknown; init: Record<string, unknown> }[] = [];
    const loader = startLoader(async (input, init) => {
        if (String(input).includes('/api/feedback/')) {
            requests.push({ input, init: init as Record<string, unknown> });
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);

    const screenshot = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], 'bug.png', { type: 'image/png' });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Checkout button is clipped.',
            email: 'bug@example.com',
            category: 'bug',
            replyConsent: true,
            reproductionContext: {
                page_path: '/checkout',
                app_version: '1.2.3',
                viewport: { width: 1200, height: 800 },
            },
            screenshot,
            turnstileToken: 'proof-token',
        },
    });

    assert.equal(requests.length, 1);
    const request = requests[0];
    assert.ok(request);
    assert.equal(request.input, `${applicationOrigin}/api/feedback/42`);
    assert.equal(request.init.method, 'POST');
    assert.equal(request.init.mode, 'cors');
    assert.equal(request.init.credentials, 'omit');
    assert.equal(request.init.headers, undefined);
    assert.ok(request.init.body instanceof FormData);

    const formData = request.init.body;
    assert.equal(formData.get('message'), 'Checkout button is clipped.');
    assert.equal(formData.get('email'), 'bug@example.com');
    assert.equal(formData.get('category'), 'bug');
    assert.equal(formData.get('reply_consent'), 'true');
    assert.equal(formData.get('turnstile_token'), 'proof-token');
    assert.equal(formData.get('reproduction_context[page_path]'), '/checkout');
    assert.equal(formData.get('reproduction_context[app_version]'), '1.2.3');
    assert.equal(formData.get('reproduction_context[viewport][width]'), '1200');
    assert.equal(formData.get('reproduction_context[viewport][height]'), '800');
    const uploaded = formData.get('screenshot');
    assert.ok(uploaded instanceof File);
    assert.equal(uploaded.name, 'bug.png');
    assert.equal(uploaded.type, 'image/png');
});

void test('rejects screenshots on non-bug categories or invalid/oversized files without sending a request', async () => {
    let requestCount = 0;
    const loader = startLoader(async (url) => {
        if (String(url).includes('/api/feedback/')) {
            requestCount += 1;
        }
        return { ok: true, json: async () => ({}) };
    });
    const iframe = loader.open();
    assert.ok(iframe);

    const validPng = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], 'bug.png', { type: 'image/png' });
    const svgFile = new File(['<svg></svg>'], 'xss.svg', { type: 'image/svg+xml' });
    const oversized = new File([new Uint8Array(5 * 1024 * 1024 + 1)], 'huge.png', { type: 'image/png' });

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Feature with screenshot',
            category: 'feature',
            screenshot: validPng,
        },
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Bug with SVG',
            category: 'bug',
            screenshot: svgFile,
        },
    });
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: {
            type: 'feedback:submit',
            message: 'Bug with oversized screenshot',
            category: 'bug',
            screenshot: oversized,
        },
    });

    assert.equal(requestCount, 0);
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
    const { loader, button } = createWidgetContext();
    const trigger = {
        isConnected: true,
        focusCount: 0,
        focus() {
            this.focusCount += 1;
        },
    };

    assert.equal(loader.getKeydownListener(), undefined);

    loader.onOpen?.({ detail: { trigger } });
    const iframe = loader.getIframe();
    assert.ok(iframe);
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

void test('ignores pre-mount postMessages and preserves WebMCP allow="tools" and postMessage relay after deferred mount', async () => {
    const feedbackPosts: unknown[] = [];
    const loader = startLoader(async (url, init) => {
        if (String(url).includes('/api/feedback/')) {
            feedbackPosts.push(JSON.parse((init as { body: string }).body));
        }
        return { ok: true, status: 201, json: async () => ({ message: 'Feedback received.' }) };
    });

    // Before iframe mount, premature postMessages must be ignored safely.
    assert.equal(loader.iframe, undefined);
    await loader.onMessage?.({
        source: createElement('iframe').contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'Before mount', category: 'bug' },
    });
    assert.equal(feedbackPosts.length, 0);

    // Once opened, iframe mounts with WebMCP allow="tools", matching id for aria-controls, and working relay.
    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.attributes.get('allow'), 'tools');
    assert.equal(iframe.attributes.get('sandbox'), 'allow-forms allow-scripts allow-same-origin');
    assert.equal(iframe.attributes.get('id'), loader.button?.attributes.get('aria-controls'));
    assert.equal(loader.button?.attributes.get('aria-expanded'), 'true');
    assert.equal(iframe.focusCount, 1);

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    assert.ok(
        iframe.contentWindow.messages.some(
            (msg) => JSON.stringify(msg.data) === JSON.stringify({ type: 'feedback:init' }),
        ),
    );
    assert.ok(
        iframe.contentWindow.messages.some(
            (msg) => JSON.stringify(msg.data) === JSON.stringify({ type: 'feedback:open' }),
        ),
    );

    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:submit', message: 'After deferred mount', category: 'feature' },
    });
    assert.deepEqual(feedbackPosts, [{ message: 'After deferred mount', category: 'feature' }]);
    assert.deepEqual(JSON.parse(JSON.stringify(iframe.contentWindow.messages.at(-1)?.data)), {
        type: 'feedback:response',
        ok: true,
        status: 201,
        error: null,
        errors: null,
        message: 'Feedback received.',
        networkError: false,
    });
});

void test('mounts hidden iframe during init when WebMCP document.modelContext is available', async () => {
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        modelContext: {
            registerTool: async () => undefined,
        },
    });

    const iframe = loader.getIframe();
    assert.ok(iframe);
    assert.equal(iframe.hidden, true);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);
    assert.equal(iframe.attributes.get('allow'), 'tools');
    assert.equal(iframe.attributes.get('sandbox'), 'allow-forms allow-scripts allow-same-origin');
    assert.equal(loader.button?.attributes.get('aria-expanded'), 'false');

    // Ready handshake initializes the passive iframe without opening the dialog.
    await loader.onMessage?.({
        source: iframe.contentWindow,
        origin: applicationOrigin,
        data: { type: 'feedback:ready' },
    });
    assert.deepEqual(
        iframe.contentWindow.messages.map((msg) => JSON.parse(JSON.stringify(msg.data))),
        [{ type: 'feedback:init' }],
    );

    // Later human click opens the already-mounted iframe rather than creating a second one.
    loader.button?.listeners.get('click')?.(undefined);
    assert.equal(loader.getIframe(), iframe);
    assert.equal(iframe.hidden, false);
    assert.equal(loader.button?.attributes.get('aria-expanded'), 'true');
});

void test('keeps iframe deferred when document.modelContext is incomplete or throws', () => {
    const incompleteLoader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        modelContext: {},
    });
    assert.equal(incompleteLoader.iframe, undefined);

    const throwingLoader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        throwOnModelContext: true,
    });
    assert.equal(throwingLoader.iframe, undefined);
});

void test('minified feedback-loader.min.js preserves lazy mount behavior when built', () => {
    const minifiedUrl = new URL('../../../public/build/feedback-loader.min.js', import.meta.url);
    if (!existsSync(minifiedUrl)) {
        return;
    }

    const minifiedSource = readFileSync(minifiedUrl, 'utf8');
    assert.ok(minifiedSource.length < source.length);
    const loader = startLoader(async () => ({ ok: true, json: async () => ({}) }), {
        scriptSource: minifiedSource,
    });
    assert.equal(loader.iframe, undefined);
    const iframe = loader.open();
    assert.ok(iframe);
    assert.equal(iframe.src, `${applicationOrigin}/embed/42?locale=en`);
});
