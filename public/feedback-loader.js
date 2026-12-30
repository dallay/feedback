(() => {
    const script = document.currentScript;
    const rawProjectId = script?.dataset.projectId;

    if (!script || !rawProjectId || !/^\d+$/.test(rawProjectId)) {
        return;
    }

    const numericProjectId = Number.parseInt(rawProjectId, 10);
    if (!Number.isSafeInteger(numericProjectId)) {
        return;
    }

    const projectId = String(numericProjectId);
    const applicationOrigin = resolveApplicationOrigin(script.src);
    if (!applicationOrigin) {
        return;
    }
    const browserLanguages =
        typeof navigator === 'undefined' ? [] : [...(navigator.languages ?? []), navigator.language ?? ''];
    const locale = resolveLocale(script.dataset.locale, browserLanguages);
    const initialization =
        script.dataset.composer === 'roomy' ? { type: 'feedback:init', composer: 'roomy' } : { type: 'feedback:init' };
    const copy = {
        en: { open: 'Share feedback', close: 'Close feedback' },
        es: { open: 'Compartir comentarios', close: 'Cerrar comentarios' },
    };
    const radiusStyles = new Map([
        ['0', '0px'],
        ['8', '8px'],
        ['16', '16px'],
        ['24', '24px'],
        ['pill', '9999px'],
    ]);
    const positionStyles = new Map([
        ['bottom-right', { top: 'auto', right: '24px', bottom: '24px', left: 'auto' }],
        ['bottom-left', { top: 'auto', right: 'auto', bottom: '24px', left: '24px' }],
        ['top-right', { top: '24px', right: '24px', bottom: 'auto', left: 'auto' }],
        ['top-left', { top: '24px', right: 'auto', bottom: 'auto', left: '24px' }],
    ]);
    const MAX_SCREENSHOT_BYTES = 5 * 1024 * 1024;
    const ALLOWED_SCREENSHOT_TYPES = new Set(['image/png', 'image/jpeg', 'image/webp']);
    const appearanceFields = [
        'button_label_en',
        'button_label_es',
        'button_background_color',
        'button_text_color',
        'button_radius',
        'button_position',
        'panel_background_color',
        'panel_text_color',
        'panel_accent_color',
        'panel_width',
    ];
    const presenceStorageKey = `margindrop:presence:${applicationOrigin}:${projectId}`;
    const presenceTtlMs = 30 * 60 * 1000;
    const maxPresenceAttempts = 3;
    const widgetId = `margindrop-widget-${projectId}`;
    let openLabel = copy[locale].open;
    let currentAppearance = null;
    let iframe = null;
    let preconnected = false;
    let presenceSent = false;
    let presenceInFlight = null;
    let presenceAttempts = 0;
    const container = document.createElement('div');
    const button = document.createElement('button');
    let widgetOpen = false;
    let hostKeydownAttached = false;
    let lastTrigger = button;
    let buttonBackgroundColor = '#18181b';
    let buttonTextColor = '#ffffff';

    container.style.position = 'fixed';
    container.style.right = '24px';
    container.style.bottom = '24px';
    container.style.zIndex = '2147483000';
    container.style.display = 'flex';
    container.style.flexDirection = 'column-reverse';
    container.style.alignItems = 'flex-end';
    container.style.gap = '8px';

    button.type = 'button';
    button.textContent = copy[locale].open;
    button.setAttribute('aria-expanded', 'false');
    button.setAttribute('aria-controls', widgetId);
    button.setAttribute('data-margindrop-launcher', '');
    button.style.border = '0';
    button.style.borderRadius = '9999px';
    button.style.padding = '12px 18px';
    button.style.background = buttonBackgroundColor;
    button.style.color = buttonTextColor;
    button.style.cursor = 'pointer';
    button.addEventListener('pointerenter', preconnectWidgetOrigin);
    button.addEventListener('focus', () => {
        preconnectWidgetOrigin();
        if (isButtonFocusVisible()) {
            button.style.outline = '2px solid #000000';
            button.style.outlineOffset = '2px';
            button.style.boxShadow = '0 0 0 2px #ffffff, 0 0 0 4px #000000';
        }
    });
    button.addEventListener('blur', () => {
        button.style.outline = '';
        button.style.outlineOffset = '';
        button.style.boxShadow = '';
    });

    button.addEventListener('click', () => {
        if (widgetOpen) {
            setWidgetOpen(false, button, true);
        } else {
            setWidgetOpen(true, button);
        }
    });

    container.appendChild(button);
    document.body.appendChild(container);
    injectLauncherFocusStyles();

    void loadWidgetAppearanceConfig();
    scheduleWidgetPresence();
    if (hasWebMcpSupport()) {
        ensureIframeMounted();
    }

    window.addEventListener('margindrop:open', (event) => {
        if (!widgetOpen) {
            setWidgetOpen(true, event?.detail?.trigger);
        }
    });

    window.addEventListener('message', async (event) => {
        const iframeWindow = iframe?.contentWindow;
        if (!iframeWindow) {
            return;
        }

        if (isWidgetReady(event, iframeWindow, applicationOrigin)) {
            iframeWindow.postMessage(initialization, applicationOrigin);
            if (widgetOpen) {
                iframeWindow.postMessage({ type: 'feedback:open' }, applicationOrigin);
            }
            recordWidgetPresence();
            return;
        }

        if (isWidgetCloseRequest(event, iframeWindow, applicationOrigin)) {
            setWidgetOpen(false, button, true);
            return;
        }

        if (isWidgetContextRequest(event, iframeWindow, applicationOrigin)) {
            iframeWindow.postMessage(
                { type: 'feedback:context', context: readReproductionContext() },
                applicationOrigin,
            );
            return;
        }

        const appearance = readWidgetAppearance(event, iframeWindow, applicationOrigin);

        if (appearance) {
            applyWidgetAppearance(appearance);
            return;
        }

        const submission = readWidgetSubmission(event, iframeWindow, applicationOrigin);

        if (!submission) {
            return;
        }

        try {
            const response = await fetch(
                `${applicationOrigin}/api/feedback/${numericProjectId}`,
                buildSubmissionRequestInit(submission),
            );
            const body = await response.json().catch(() => ({}));

            iframeWindow.postMessage(
                {
                    type: 'feedback:response',
                    ok: response.ok,
                    status: typeof response.status === 'number' ? response.status : null,
                    error: typeof body.error === 'string' ? body.error : null,
                    errors: body.errors ?? null,
                    message: body.message ?? null,
                    networkError: false,
                },
                applicationOrigin,
            );
        } catch {
            iframeWindow.postMessage(
                {
                    type: 'feedback:response',
                    ok: false,
                    status: null,
                    error: null,
                    errors: null,
                    message: null,
                    networkError: true,
                },
                applicationOrigin,
            );
        }
    });

    function handleHostKeydown(event) {
        if (!widgetOpen || event.key !== 'Escape' || event.defaultPrevented) {
            return;
        }

        event.preventDefault?.();
        setWidgetOpen(false, button, true);
    }

    function hasWebMcpSupport() {
        try {
            return typeof document.modelContext?.registerTool === 'function';
        } catch {
            return false;
        }
    }

    function preconnectWidgetOrigin() {
        if (preconnected || !document.head || typeof document.head.appendChild !== 'function') {
            return;
        }

        preconnected = true;
        const link = document.createElement('link');
        link.setAttribute('rel', 'preconnect');
        link.setAttribute('href', applicationOrigin);
        document.head.appendChild(link);
    }

    function ensureIframeMounted() {
        if (iframe) {
            return iframe;
        }

        const frame = document.createElement('iframe');
        frame.title = openLabel;
        frame.setAttribute('id', widgetId);
        const iframeUrl = new URL(`/embed/${numericProjectId}`, applicationOrigin);
        iframeUrl.searchParams.set('locale', locale);
        frame.hidden = true;
        frame.referrerPolicy = 'no-referrer';
        frame.setAttribute('sandbox', 'allow-forms allow-scripts allow-same-origin');
        frame.setAttribute('allow', 'tools');
        frame.style.width = 'min(380px, calc(100vw - 32px))';
        frame.style.height = 'min(560px, calc(100vh - 100px))';
        frame.style.border = '0';
        frame.style.borderRadius = '16px';
        frame.style.background = '#ffffff';
        frame.style.boxShadow = '0 20px 50px rgba(0, 0, 0, 0.2)';
        frame.addEventListener('load', () => {
            frame.contentWindow?.postMessage(initialization, applicationOrigin);
            if (widgetOpen) {
                frame.contentWindow?.postMessage({ type: 'feedback:open' }, applicationOrigin);
            }
        });

        iframe = frame;
        if (currentAppearance) {
            applyIframeAppearance(currentAppearance);
        }

        container.appendChild(frame);
        frame.src = iframeUrl.toString();

        return frame;
    }

    function setWidgetOpen(open, trigger = button, restoreFocus = false) {
        if (open && !widgetOpen) {
            lastTrigger = isFocusableTrigger(trigger) ? trigger : button;
        }

        const frame = open ? ensureIframeMounted() : iframe;
        widgetOpen = open;
        if (open && !hostKeydownAttached) {
            window.addEventListener('keydown', handleHostKeydown);
            hostKeydownAttached = true;
        } else if (!open && hostKeydownAttached) {
            window.removeEventListener?.('keydown', handleHostKeydown);
            hostKeydownAttached = false;
        }

        if (frame) {
            frame.hidden = !open;
        }
        button.textContent = open ? copy[locale].close : openLabel;
        button.setAttribute('aria-expanded', String(open));
        if (open && frame) {
            frame.focus();
        }
        frame?.contentWindow?.postMessage({ type: open ? 'feedback:open' : 'feedback:close' }, applicationOrigin);

        if (open) {
            recordWidgetPresence();
        }

        if (!open && restoreFocus) {
            lastTrigger.focus();
        }
    }

    function isButtonFocusVisible() {
        if (typeof button.matches !== 'function') {
            return true;
        }

        try {
            return button.matches(':focus-visible');
        } catch {
            return true;
        }
    }

    function injectLauncherFocusStyles() {
        try {
            if (
                typeof document.getElementById === 'function' &&
                document.getElementById('margindrop-launcher-styles')
            ) {
                return;
            }

            const style = document.createElement('style');
            style.setAttribute('id', 'margindrop-launcher-styles');
            style.textContent =
                'button[data-margindrop-launcher]:focus-visible{outline:2px solid #000000 !important;outline-offset:2px !important;box-shadow:0 0 0 2px #ffffff,0 0 0 4px #000000 !important;}';
            const target =
                document.head && typeof document.head.appendChild === 'function' ? document.head : document.body;
            target.appendChild(style);
        } catch {
            // Strict CSP environments may block injected <style> elements; inline focus/blur handlers remain active.
        }
    }

    function isFocusableTrigger(value) {
        return (
            value !== null &&
            typeof value === 'object' &&
            typeof value.focus === 'function' &&
            value.isConnected === true
        );
    }

    function resolveApplicationOrigin(src) {
        if (typeof src !== 'string' || src === '') {
            return null;
        }

        try {
            const parsed = new URL(src);
            if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
                return null;
            }
            return parsed.origin;
        } catch {
            return null;
        }
    }

    function resolveLocale(explicitLocale, languages) {
        if (explicitLocale === 'en' || explicitLocale === 'es') {
            return explicitLocale;
        }

        for (const language of languages) {
            if (typeof language !== 'string') {
                continue;
            }

            const baseLanguage = language.toLowerCase().split(/[-_]/, 1)[0];
            if (baseLanguage === 'en' || baseLanguage === 'es') {
                return baseLanguage;
            }
        }

        return 'en';
    }

    function readWidgetSubmission(event, iframeWindow, origin) {
        if (
            event.source !== iframeWindow ||
            event.origin !== origin ||
            typeof event.data !== 'object' ||
            event.data === null
        ) {
            return null;
        }

        if (!isValidSubmissionPayload(event.data)) {
            return null;
        }

        return buildSubmissionPayload(event.data);
    }

    function isValidOptionalEmail(email) {
        return email === undefined || email === null || (typeof email === 'string' && email.length <= 254);
    }

    function isValidOptionalTurnstileToken(token) {
        return token === undefined || (typeof token === 'string' && token.length <= 2048 && token.trim() !== '');
    }

    function isValidOptionalReplyConsent(replyConsent) {
        return replyConsent === undefined || replyConsent === null || typeof replyConsent === 'boolean';
    }

    function isValidOptionalScreenshot(category, screenshot) {
        return screenshot === undefined || screenshot === null || (category === 'bug' && isValidScreenshot(screenshot));
    }

    function isValidSubmissionPayload(data) {
        if (data.type !== 'feedback:submit' || typeof data.message !== 'string') {
            return false;
        }

        if (data.message.trim() === '' || data.message.length > 2000) {
            return false;
        }

        const category = data.category;
        if (category !== undefined && category !== null && !isFeedbackCategory(category)) {
            return false;
        }

        if (
            !isValidOptionalEmail(data.email) ||
            !isValidOptionalTurnstileToken(data.turnstileToken) ||
            !isValidOptionalReplyConsent(data.replyConsent)
        ) {
            return false;
        }

        if (
            data.reproductionContext !== undefined &&
            category === 'bug' &&
            !isValidReproductionContext(data.reproductionContext)
        ) {
            return false;
        }

        return isValidOptionalScreenshot(category, data.screenshot);
    }

    function buildSubmissionPayload(data) {
        const submission = { message: data.message };

        if (typeof data.turnstileToken === 'string') {
            submission.turnstile_token = data.turnstileToken;
        }

        if (typeof data.email === 'string' && data.email.trim() !== '') {
            submission.email = data.email;
        }

        if (isFeedbackCategory(data.category)) {
            submission.category = data.category;
        }

        if (data.replyConsent === true) {
            submission.reply_consent = true;
        }

        if (data.category === 'bug' && data.reproductionContext !== undefined) {
            submission.reproduction_context = data.reproductionContext;
        }

        if (data.category === 'bug' && data.screenshot !== undefined && data.screenshot !== null) {
            submission.screenshot = data.screenshot;
        }

        return submission;
    }

    function isValidScreenshot(value) {
        if (typeof value !== 'object' || value === null) {
            return false;
        }

        const type = typeof value.type === 'string' ? value.type.split(';', 1)[0].trim().toLowerCase() : '';
        const size = value.size;
        const isBlobLike =
            (typeof Blob !== 'undefined' && value instanceof Blob) ||
            (typeof value.arrayBuffer === 'function' && typeof value.slice === 'function');

        return (
            isBlobLike &&
            ALLOWED_SCREENSHOT_TYPES.has(type) &&
            Number.isFinite(size) &&
            size > 0 &&
            size <= MAX_SCREENSHOT_BYTES
        );
    }

    function buildSubmissionRequestInit(submission) {
        if (!submission.screenshot) {
            return {
                method: 'POST',
                mode: 'cors',
                credentials: 'omit',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(submission),
            };
        }

        const formData = new FormData();
        formData.append('message', submission.message);

        if (typeof submission.turnstile_token === 'string') {
            formData.append('turnstile_token', submission.turnstile_token);
        }

        if (typeof submission.email === 'string') {
            formData.append('email', submission.email);
        }

        if (typeof submission.category === 'string') {
            formData.append('category', submission.category);
        }

        if (submission.reply_consent === true) {
            formData.append('reply_consent', 'true');
        }

        if (submission.reproduction_context) {
            const context = submission.reproduction_context;
            if (typeof context.page_path === 'string') {
                formData.append('reproduction_context[page_path]', context.page_path);
            }
            if (typeof context.app_version === 'string') {
                formData.append('reproduction_context[app_version]', context.app_version);
            }
            if (context.viewport) {
                formData.append('reproduction_context[viewport][width]', String(context.viewport.width));
                formData.append('reproduction_context[viewport][height]', String(context.viewport.height));
            }
        }

        const filename =
            typeof submission.screenshot.name === 'string' && submission.screenshot.name.trim() !== ''
                ? submission.screenshot.name
                : 'screenshot';
        formData.append('screenshot', submission.screenshot, filename);

        return {
            method: 'POST',
            mode: 'cors',
            credentials: 'omit',
            body: formData,
        };
    }

    function isWidgetContextRequest(event, iframeWindow, origin) {
        return (
            event.source === iframeWindow &&
            event.origin === origin &&
            typeof event.data === 'object' &&
            event.data !== null &&
            !Array.isArray(event.data) &&
            event.data.type === 'feedback:context-request'
        );
    }

    function readReproductionContext() {
        const routeTemplate = script.dataset.routeTemplate;
        return {
            page_path: isSafePathTemplate(routeTemplate) ? routeTemplate : null,
            app_version: readSafeAppVersion(script.dataset.appVersion),
            viewport: readViewport(window.innerWidth, window.innerHeight),
        };
    }

    function isSafePathTemplate(value) {
        if (
            typeof value !== 'string' ||
            value.length > 512 ||
            !value.startsWith('/') ||
            value.startsWith('//') ||
            /[?#\\%\u0000-\u001f\u007f]/.test(value)
        ) {
            return false;
        }

        if (value === '/') {
            return true;
        }

        const path = value.endsWith('/') ? value.slice(0, -1) : value;
        return path
            .slice(1)
            .split('/')
            .every((segment) => {
                return /^[A-Za-z_-]+$/.test(segment) || /^:[A-Za-z]\w*$/.test(segment);
            });
    }

    function readSafeAppVersion(value) {
        return typeof value === 'string' && /^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$/.test(value) ? value : null;
    }

    function readViewport(width, height) {
        const coarseWidth = coarseViewportDimension(width);
        const coarseHeight = coarseViewportDimension(height);

        return coarseWidth !== null && coarseHeight !== null
            ? {
                  width: coarseWidth,
                  height: coarseHeight,
              }
            : null;
    }

    function coarseViewportDimension(value) {
        if (!Number.isSafeInteger(value) || value < 1) {
            return null;
        }

        return Math.min(10_000, Math.max(100, Math.round(value / 100) * 100));
    }

    function isValidReproductionContext(value) {
        if (
            typeof value !== 'object' ||
            value === null ||
            Array.isArray(value) ||
            Object.keys(value).some((key) => !['page_path', 'app_version', 'viewport'].includes(key))
        ) {
            return false;
        }

        const pagePath = value.page_path;
        const appVersion = value.app_version;
        const viewport = value.viewport;

        return (
            (pagePath === null || isSafePathTemplate(pagePath)) &&
            (appVersion === null ||
                (typeof appVersion === 'string' && readSafeAppVersion(appVersion) === appVersion)) &&
            (viewport === null ||
                (typeof viewport === 'object' &&
                    viewport !== null &&
                    !Array.isArray(viewport) &&
                    Object.keys(viewport).length === 2 &&
                    Number.isInteger(viewport.width) &&
                    Number.isInteger(viewport.height) &&
                    viewport.width >= 100 &&
                    viewport.width <= 10_000 &&
                    viewport.width % 100 === 0 &&
                    viewport.height >= 100 &&
                    viewport.height <= 10_000 &&
                    viewport.height % 100 === 0))
        );
    }

    function isFeedbackCategory(category) {
        return ['bug', 'feature', 'question', 'praise'].includes(category);
    }

    function isWidgetReady(event, iframeWindow, origin) {
        return (
            event.source === iframeWindow &&
            event.origin === origin &&
            typeof event.data === 'object' &&
            event.data !== null &&
            !Array.isArray(event.data) &&
            event.data.type === 'feedback:ready'
        );
    }

    function shouldRecordPresence() {
        try {
            const raw = window.sessionStorage?.getItem(presenceStorageKey);
            if (!raw) {
                return true;
            }
            const recordedAt = Number(raw);
            return !Number.isFinite(recordedAt) || Date.now() - recordedAt >= presenceTtlMs;
        } catch {
            return true;
        }
    }

    function markPresenceRecorded() {
        try {
            window.sessionStorage?.setItem(presenceStorageKey, String(Date.now()));
        } catch {
            // Storage may be unavailable in restricted contexts.
        }
    }

    function scheduleWidgetPresence() {
        if (!shouldRecordPresence()) {
            return;
        }

        if (typeof window.requestIdleCallback === 'function') {
            window.requestIdleCallback(() => recordWidgetPresence(), { timeout: 2000 });
        } else if (typeof setTimeout === 'function') {
            setTimeout(() => recordWidgetPresence(), 0);
        } else {
            recordWidgetPresence();
        }
    }

    async function sendWidgetPresence() {
        try {
            const response = await fetch(`${applicationOrigin}/api/widget-presence/${numericProjectId}`, {
                method: 'POST',
                mode: 'cors',
                credentials: 'omit',
                cache: 'no-store',
                keepalive: true,
            });
            if (response?.status === 204) {
                presenceSent = true;
                markPresenceRecorded();
            }
        } catch {
            // Bounded retry remains available on subsequent interaction or reload.
        }
    }

    function recordWidgetPresence() {
        if (presenceSent || presenceInFlight || presenceAttempts >= maxPresenceAttempts || !shouldRecordPresence()) {
            return;
        }

        presenceAttempts += 1;
        presenceInFlight = sendWidgetPresence().finally(() => {
            presenceInFlight = null;
        });
    }

    async function loadWidgetAppearanceConfig() {
        try {
            const response = await fetch(`${applicationOrigin}/api/widget-config/${numericProjectId}`, {
                mode: 'cors',
                credentials: 'omit',
            });
            if (!response.ok) {
                return;
            }
            const payload = await response.json().catch(() => null);
            let appearance = null;
            if (isAppearanceObject(payload?.appearance)) {
                appearance = payload.appearance;
            } else if (isAppearanceObject(payload)) {
                appearance = payload;
            }
            if (appearance) {
                applyWidgetAppearance(appearance);
            }
        } catch {
            // Keep default launcher appearance when config is unreachable.
        }
    }

    function isWidgetCloseRequest(event, iframeWindow, origin) {
        return (
            event.source === iframeWindow &&
            event.origin === origin &&
            typeof event.data === 'object' &&
            event.data !== null &&
            !Array.isArray(event.data) &&
            event.data.type === 'feedback:close'
        );
    }

    function isAppearanceObject(value) {
        return (
            typeof value === 'object' &&
            value !== null &&
            !Array.isArray(value) &&
            Object.keys(value).length === appearanceFields.length &&
            appearanceFields.every((field) => Object.hasOwn(value, field))
        );
    }

    function readWidgetAppearance(event, iframeWindow, origin) {
        if (
            event.source !== iframeWindow ||
            event.origin !== origin ||
            typeof event.data !== 'object' ||
            event.data === null
        ) {
            return null;
        }

        const data = event.data;

        if (data.type !== 'feedback:appearance' || !isAppearanceObject(data.appearance)) {
            return null;
        }

        return data.appearance;
    }

    function applyWidgetAppearance(appearance) {
        currentAppearance = appearance;
        const buttonLabel = locale === 'es' ? appearance.button_label_es : appearance.button_label_en;
        openLabel = isButtonLabel(buttonLabel) ? buttonLabel : copy[locale].open;
        button.textContent = widgetOpen ? copy[locale].close : openLabel;

        if (isColor(appearance.button_background_color)) {
            buttonBackgroundColor = appearance.button_background_color;
            button.style.background = buttonBackgroundColor;
        }
        if (isColor(appearance.button_text_color)) {
            buttonTextColor = appearance.button_text_color;
        }
        button.style.color = ensureContrastColor(buttonTextColor, buttonBackgroundColor, 4.5);

        const radius = radiusStyles.get(appearance.button_radius);
        if (radius) {
            button.style.borderRadius = radius;
        }

        const position = positionStyles.get(appearance.button_position);
        if (position) {
            container.style.top = position.top;
            container.style.right = position.right;
            container.style.bottom = position.bottom;
            container.style.left = position.left;
            container.style.flexDirection = appearance.button_position.startsWith('top-') ? 'column' : 'column-reverse';
            container.style.alignItems = appearance.button_position.endsWith('-left') ? 'flex-start' : 'flex-end';
        }

        if (iframe) {
            applyIframeAppearance(appearance);
        }
    }

    function applyIframeAppearance(appearance) {
        if (!iframe) {
            return;
        }

        iframe.title = openLabel;
        const panelWidth = appearance.panel_width;
        if (Number.isInteger(panelWidth) && panelWidth >= 320 && panelWidth <= 520) {
            iframe.style.width = `min(${panelWidth}px, calc(100vw - 32px))`;
        }
        if (isColor(appearance.panel_background_color)) {
            iframe.style.background = appearance.panel_background_color;
        }
    }

    function isButtonLabel(value) {
        return typeof value === 'string' && value.trim() !== '' && Array.from(value).length <= 40;
    }

    function isColor(value) {
        return typeof value === 'string' && /^#[\da-f]{6}$/i.test(value);
    }

    function relativeLuminance(color) {
        const channelLuminance = (channel) => {
            const normalized = channel / 255;
            return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
        };
        const red = channelLuminance(Number.parseInt(color.slice(1, 3), 16));
        const green = channelLuminance(Number.parseInt(color.slice(3, 5), 16));
        const blue = channelLuminance(Number.parseInt(color.slice(5, 7), 16));

        return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    }

    function contrastRatio(foreground, background) {
        if (!isColor(foreground) || !isColor(background)) {
            return null;
        }

        const foregroundLuminance = relativeLuminance(foreground);
        const backgroundLuminance = relativeLuminance(background);
        const lighter = Math.max(foregroundLuminance, backgroundLuminance);
        const darker = Math.min(foregroundLuminance, backgroundLuminance);

        return (lighter + 0.05) / (darker + 0.05);
    }

    function contrastingTextColor(backgroundColor) {
        return relativeLuminance(backgroundColor) > 0.179 ? '#000000' : '#ffffff';
    }

    function ensureContrastColor(foreground, background, minRatio) {
        const ratio = contrastRatio(foreground, background);
        if (ratio !== null && ratio < minRatio) {
            return contrastingTextColor(background);
        }

        return foreground;
    }
})();
