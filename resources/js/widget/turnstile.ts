const scriptUrl =
    'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit&onload=margindropTurnstileReady';

type Turnstile = {
    render(
        container: HTMLElement,
        options: {
            sitekey: string;
            action: string;
            execution: 'execute';
            appearance: 'interaction-only';
            size: 'compact';
            language: string;
            callback: (token: string) => void;
            'error-callback': () => void;
            'expired-callback': () => void;
            'timeout-callback': () => void;
        },
    ): string;
    execute(widget: string): void;
    remove(widget: string): void;
};

let loading: Promise<Turnstile> | undefined;

function loadTurnstile(): Promise<Turnstile> {
    const browser = window as Window & { turnstile?: Turnstile; margindropTurnstileReady?: () => void };
    loading ??= new Promise<Turnstile>((resolve, reject) => {
        const script = document.createElement('script');
        const cleanup = () => {
            clearTimeout(timer);
            delete browser.margindropTurnstileReady;
        };
        const fail = () => {
            cleanup();
            script.remove();
            reject(new Error('Verification unavailable.'));
        };
        const timer = setTimeout(fail, 8000);
        browser.margindropTurnstileReady = () => {
            const api = browser.turnstile;
            if (api) {
                cleanup();
                resolve(api);
            } else {
                fail();
            }
        };
        script.src = scriptUrl;
        script.async = true;
        script.addEventListener('error', fail, { once: true });
        document.head.append(script);
    }).catch((error: unknown) => {
        loading = undefined;
        throw error;
    });

    return loading;
}

/** Start the challenge only when someone submits; discard the widget and proof after each attempt. */
export async function verifyWidgetVisitor(container: HTMLElement, siteKey: string, language: string): Promise<string> {
    const api = await loadTurnstile();
    let widget: string | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
        return await new Promise<string>((resolve, reject) => {
            const fail = () => reject(new Error('Verification was not completed.'));
            timer = setTimeout(fail, 90_000);
            widget = api.render(container, {
                sitekey: siteKey,
                action: 'widget_feedback',
                execution: 'execute',
                appearance: 'interaction-only',
                size: 'compact',
                language,
                callback: resolve,
                'error-callback': fail,
                'expired-callback': fail,
                'timeout-callback': fail,
            });
            api.execute(widget);
        });
    } finally {
        clearTimeout(timer);
        if (widget !== undefined) {
            api.remove(widget);
        }
    }
}
