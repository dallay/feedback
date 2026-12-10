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
    const copy = {
        en: { open: 'Share feedback', close: 'Close feedback' },
        es: { open: 'Compartir comentarios', close: 'Cerrar comentarios' },
    };
    const container = document.createElement('div');
    const button = document.createElement('button');
    const iframe = document.createElement('iframe');

    container.style.position = 'fixed';
    container.style.right = '24px';
    container.style.bottom = '24px';
    container.style.zIndex = '2147483000';

    button.type = 'button';
    button.textContent = copy[locale].open;
    button.setAttribute('aria-expanded', 'false');
    button.style.border = '0';
    button.style.borderRadius = '9999px';
    button.style.padding = '12px 18px';
    button.style.background = '#18181b';
    button.style.color = '#ffffff';
    button.style.cursor = 'pointer';

    iframe.title = copy[locale].open;
    const iframeUrl = new URL(`${applicationOrigin}/embed/${encodeURIComponent(projectId)}`);
    iframeUrl.searchParams.set('locale', locale);
    iframe.src = iframeUrl.toString();
    iframe.hidden = true;
    iframe.referrerPolicy = 'no-referrer';
    iframe.setAttribute('sandbox', 'allow-forms allow-scripts allow-same-origin');
    iframe.style.width = 'min(380px, calc(100vw - 32px))';
    iframe.style.height = 'min(560px, calc(100vh - 100px))';
    iframe.style.border = '0';
    iframe.style.borderRadius = '16px';
    iframe.style.background = '#ffffff';
    iframe.style.boxShadow = '0 20px 50px rgba(0, 0, 0, 0.2)';
    iframe.addEventListener('load', () => {
        iframe.contentWindow?.postMessage({ type: 'feedback:init' }, applicationOrigin);
    });

    button.addEventListener('click', () => {
        iframe.hidden = !iframe.hidden;
        button.textContent = iframe.hidden ? copy[locale].open : copy[locale].close;
        button.setAttribute('aria-expanded', String(!iframe.hidden));
    });

    container.appendChild(iframe);
    container.appendChild(button);
    document.body.appendChild(container);

    window.addEventListener('message', async (event) => {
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
                { type: 'feedback:response', ok: response.ok, errors: body.errors ?? null, message: body.message ?? null },
                applicationOrigin,
            );
        } catch {
            iframe.contentWindow.postMessage(
                { type: 'feedback:response', ok: false, errors: null, message: 'Unable to submit. Please try again.' },
                applicationOrigin,
            );
        }
    });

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
        if (event.source !== iframeWindow || event.origin !== origin || typeof event.data !== 'object' || event.data === null) {
            return null;
        }

        const data = event.data;
        const email = data.email;

        if (
            data.type !== 'feedback:submit' ||
            typeof data.message !== 'string' ||
            data.message.trim() === '' ||
            data.message.length > 2000 ||
            (email !== undefined && email !== null && (typeof email !== 'string' || email.length > 254))
        ) {
            return null;
        }

        const submission = { message: data.message };

        if (typeof email === 'string' && email.trim() !== '') {
            submission.email = email;
        }

        return submission;
    }
})();