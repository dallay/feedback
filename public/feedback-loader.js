(() => {
    const script = document.currentScript;
    const projectId = script?.dataset.projectId;

    if (!script || !projectId || !/^\d+$/.test(projectId)) {
        return;
    }

    const applicationOrigin = new URL(script.src, document.baseURI).origin;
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
    let openLabel = copy[locale].open;
    const container = document.createElement('div');
    const button = document.createElement('button');
    const iframe = document.createElement('iframe');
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
    button.setAttribute('data-margindrop-launcher', '');
    button.style.border = '0';
    button.style.borderRadius = '9999px';
    button.style.padding = '12px 18px';
    button.style.background = buttonBackgroundColor;
    button.style.color = buttonTextColor;
    button.style.cursor = 'pointer';
    button.addEventListener('focus', () => {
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

    iframe.title = copy[locale].open;
    iframe.setAttribute('id', `margindrop-widget-${projectId}`);
    button.setAttribute('aria-controls', `margindrop-widget-${projectId}`);
    const iframeUrl = new URL(`${applicationOrigin}/embed/${encodeURIComponent(projectId)}`);
    iframeUrl.searchParams.set('locale', locale);
    iframe.src = iframeUrl.toString();
    iframe.hidden = true;
    iframe.referrerPolicy = 'no-referrer';
    iframe.setAttribute('sandbox', 'allow-forms allow-scripts allow-same-origin');
    iframe.setAttribute('allow', 'tools');
    iframe.style.width = 'min(380px, calc(100vw - 32px))';
    iframe.style.height = 'min(560px, calc(100vh - 100px))';
    iframe.style.border = '0';
    iframe.style.borderRadius = '16px';
    iframe.style.background = '#ffffff';
    iframe.style.boxShadow = '0 20px 50px rgba(0, 0, 0, 0.2)';
    iframe.addEventListener('load', () => {
        iframe.contentWindow?.postMessage(initialization, applicationOrigin);
        if (widgetOpen) {
            iframe.contentWindow?.postMessage({ type: 'feedback:open' }, applicationOrigin);
        }
    });

    button.addEventListener('click', () => {
        if (widgetOpen) {
            setWidgetOpen(false, button, true);
        } else {
            setWidgetOpen(true, button);
        }
    });

    container.appendChild(button);
    container.appendChild(iframe);
    document.body.appendChild(container);
    injectLauncherFocusStyles();

    window.addEventListener('margindrop:open', (event) => {
        if (!widgetOpen) {
            setWidgetOpen(true, event?.detail?.trigger);
        }
    });

    window.addEventListener('message', async (event) => {
        if (isWidgetReady(event, iframe.contentWindow, applicationOrigin)) {
            iframe.contentWindow.postMessage(initialization, applicationOrigin);
            if (widgetOpen) {
                iframe.contentWindow.postMessage({ type: 'feedback:open' }, applicationOrigin);
            }
            recordWidgetPresence();
            return;
        }

        if (isWidgetCloseRequest(event, iframe.contentWindow, applicationOrigin)) {
            setWidgetOpen(false, button, true);
            return;
        }

        if (isWidgetContextRequest(event, iframe.contentWindow, applicationOrigin)) {
            iframe.contentWindow.postMessage(
                { type: 'feedback:context', context: readReproductionContext() },
                applicationOrigin,
            );
            return;
        }

        const appearance = readWidgetAppearance(event, iframe.contentWindow, applicationOrigin);

        if (appearance) {
            applyWidgetAppearance(appearance);
            return;
        }

        const submission = readWidgetSubmission(event, iframe.contentWindow, applicationOrigin);

        if (!submission || !iframe.contentWindow) {
            return;
        }

        try {
            const response = await fetch(`${applicationOrigin}/api/feedback/${encodeURIComponent(projectId)}`, {
                method: 'POST',
                mode: 'cors',
                credentials: 'omit',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(submission),
            });
            const body = await response.json().catch(() => ({}));

            iframe.contentWindow.postMessage(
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
            iframe.contentWindow.postMessage(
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

    function setWidgetOpen(open, trigger = button, restoreFocus = false) {
        if (open && !widgetOpen) {
            lastTrigger = isFocusableTrigger(trigger) ? trigger : button;
        }

        widgetOpen = open;
        if (open && !hostKeydownAttached) {
            window.addEventListener('keydown', handleHostKeydown);
            hostKeydownAttached = true;
        } else if (!open && hostKeydownAttached) {
            window.removeEventListener?.('keydown', handleHostKeydown);
            hostKeydownAttached = false;
        }

        iframe.hidden = !open;
        button.textContent = open ? copy[locale].close : openLabel;
        button.setAttribute('aria-expanded', String(open));
        if (open) {
            iframe.focus();
        }
        iframe.contentWindow?.postMessage({ type: open ? 'feedback:open' : 'feedback:close' }, applicationOrigin);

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

        const data = event.data;
        const email = data.email;
        const category = data.category;
        const replyConsent = data.replyConsent;
        const reproductionContext = data.reproductionContext;
        const turnstileToken = data.turnstileToken;

        if (
            data.type !== 'feedback:submit' ||
            typeof data.message !== 'string' ||
            data.message.trim() === '' ||
            data.message.length > 2000 ||
            (email !== undefined && email !== null && (typeof email !== 'string' || email.length > 254)) ||
            (category !== undefined && category !== null && !isFeedbackCategory(category)) ||
            (replyConsent !== undefined && replyConsent !== null && typeof replyConsent !== 'boolean') ||
            (turnstileToken !== undefined &&
                (typeof turnstileToken !== 'string' || turnstileToken.length > 2048 || turnstileToken.trim() === '')) ||
            (reproductionContext !== undefined &&
                category === 'bug' &&
                !isValidReproductionContext(reproductionContext))
        ) {
            return null;
        }

        const submission = { message: data.message };

        if (typeof turnstileToken === 'string') {
            submission.turnstile_token = turnstileToken;
        }

        if (typeof email === 'string' && email.trim() !== '') {
            submission.email = email;
        }

        if (isFeedbackCategory(category)) {
            submission.category = category;
        }

        if (replyConsent === true) {
            submission.reply_consent = true;
        }

        if (category === 'bug' && reproductionContext !== undefined) {
            submission.reproduction_context = reproductionContext;
        }

        return submission;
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

    function recordWidgetPresence() {
        void fetch(`${applicationOrigin}/api/widget-presence/${encodeURIComponent(projectId)}`, {
            method: 'POST',
            mode: 'cors',
            credentials: 'omit',
            cache: 'no-store',
        }).catch(() => {});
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

        if (
            data.type !== 'feedback:appearance' ||
            typeof data.appearance !== 'object' ||
            data.appearance === null ||
            Array.isArray(data.appearance) ||
            Object.keys(data.appearance).length !== appearanceFields.length ||
            !appearanceFields.every((field) => Object.hasOwn(data.appearance, field))
        ) {
            return null;
        }

        return data.appearance;
    }

    function applyWidgetAppearance(appearance) {
        const buttonLabel = locale === 'es' ? appearance.button_label_es : appearance.button_label_en;
        openLabel = isButtonLabel(buttonLabel) ? buttonLabel : copy[locale].open;
        button.textContent = widgetOpen ? copy[locale].close : openLabel;
        iframe.title = openLabel;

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
