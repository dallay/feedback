import { expect } from './owner-auth.js';

export const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
export const projectId = process.env.E2E_PROJECT_ID;
export const allowedOrigin = 'http://127.0.0.1:4173';
export const disallowedOrigin = 'http://127.0.0.1:4174';

if (!projectId) {
    throw new Error('E2E_PROJECT_ID must be set by the synthetic database seed.');
}

export function hostUrl(origin, widgetProjectId = projectId, options = {}) {
    const url = new URL('/', origin);
    url.searchParams.set('appUrl', appUrl);
    url.searchParams.set('projectId', widgetProjectId);
    if (options.pagePath) {
        url.searchParams.set('pagePath', options.pagePath);
    }
    if (options.routeTemplate) {
        url.searchParams.set('routeTemplate', options.routeTemplate);
    }
    if (options.appVersion) {
        url.searchParams.set('appVersion', options.appVersion);
    }
    if (options.composer) {
        url.searchParams.set('composer', options.composer);
    }
    if (options.locale) {
        url.searchParams.set('locale', options.locale);
    }
    return url.toString();
}

export async function assertRoomyComposerKeyboardReachable(page, viewport) {
    // Step 1: Set the target viewport and measure the default composer height as a baseline.
    await page.setViewportSize(viewport);
    let defaultHeight;
    let roomyHeight;
    for (const composer of [undefined, 'roomy']) {
        await page.goto(hostUrl(allowedOrigin, projectId, { composer }));
        await page.getByRole('button', { name: 'Share feedback' }).click();
        const widget = page.frameLocator('iframe[title="Share feedback"]');
        const textarea = widget.getByLabel('Message');
        await expect(textarea).toBeVisible();

        const minHeight = await textarea.evaluate((element) => Number.parseFloat(getComputedStyle(element).minHeight));
        if (!composer) {
            defaultHeight = minHeight;
            continue;
        }

        roomyHeight = minHeight;
        // Step 2: Confirm the roomy composer is taller, accepts keyboard input, and keeps Send reachable.
        expect(minHeight).toBeGreaterThan(defaultHeight);
        expect(minHeight).toBeGreaterThanOrEqual(96);
        await textarea.focus();
        await page.keyboard.type('Roomier composer, no submission.');
        await expect(textarea).toHaveValue('Roomier composer, no submission.');

        const send = widget.getByRole('button', { name: 'Send feedback' });
        for (let tab = 0; tab < 8; tab += 1) {
            await page.keyboard.press('Tab');
            if (await send.evaluate((button) => button === button.ownerDocument.activeElement)) break;
        }
        await expect(send).toBeFocused();
        await expect(send).toBeInViewport();

        // Step 3: Dismiss via Escape and verify focus returns to the launcher.
        await page.keyboard.press('Escape');
        await expect(page.getByRole('button', { name: 'Share feedback' })).toBeFocused();
    }

    return { defaultHeight, roomyHeight };
}

export async function assertLocalizedWidgetErrorMapping(page, localeConfig) {
    const draftMessage = 'Sixteen chars!!!';
    const draftEmail = 'visitor@example.com';

    // Step 1: Open the widget in the target locale and fill all fields while verifying live character counts.
    await page.goto(
        hostUrl(allowedOrigin, projectId, {
            locale: localeConfig.locale,
            routeTemplate: '/checkout',
            appVersion: '3.0.0',
        }),
    );

    const widgetToggle = page.locator('button[aria-expanded]');
    await widgetToggle.click();
    const widget = page.frameLocator(`iframe[title="${localeConfig.toggleName}"]`);

    await expect(widget.getByText(localeConfig.initialCounter, { exact: true })).toBeVisible();
    await widget.locator('#feedback-category').selectOption({ label: localeConfig.categoryBug });
    await widget.getByRole('checkbox', { name: localeConfig.contextLabel }).check();
    await expect(widget.getByText('/checkout', { exact: true })).toBeVisible();
    await widget.getByLabel(localeConfig.messageLabel).fill(draftMessage);
    await expect(widget.getByText(localeConfig.typedCounter, { exact: true })).toBeVisible();
    await widget.getByRole('textbox', { name: localeConfig.emailLabel }).fill(draftEmail);
    await widget.getByRole('checkbox', { name: localeConfig.replyConsentLabel }).check();

    // Step 2: Queue structured HTTP and network failures followed by a 201 success response.
    const outcomes = [
        {
            status: 429,
            body: { error: 'Too many submissions.' },
            expectedText:
                localeConfig.locale === 'en'
                    ? 'You have reached the limit of 5 submissions per minute. Wait a minute and try again.'
                    : 'Alcanzaste el límite de 5 envíos por minuto. Espera un minuto e inténtalo de nuevo.',
        },
        {
            status: 403,
            body: { error: 'Origin not allowed.' },
            expectedText:
                localeConfig.locale === 'en'
                    ? 'This website is not authorized to send feedback here. Contact the site owner if this keeps happening.'
                    : 'Este sitio web no está autorizado para enviar comentarios aquí. Contacta al propietario del sitio si el problema continúa.',
        },
        {
            status: 422,
            body: { errors: { reproduction_context: ['Invalid context.'] } },
            expectedText:
                localeConfig.locale === 'en'
                    ? 'The attached reproduction context could not be accepted. Turn off reproduction context and try again.'
                    : 'No se pudo aceptar el contexto de reproducción adjunto. Desactiva el contexto de reproducción e inténtalo de nuevo.',
        },
        {
            status: 503,
            body: { message: 'Internal outage detail' },
            expectedText:
                localeConfig.locale === 'en'
                    ? 'The feedback service is temporarily unavailable. Your message is still here. Try again in a moment.'
                    : 'El servicio de comentarios no está disponible temporalmente. Tu mensaje sigue aquí. Inténtalo de nuevo en un momento.',
        },
        {
            abort: true,
            expectedText:
                localeConfig.locale === 'en'
                    ? 'Could not reach the feedback service. Check your connection and try again.'
                    : 'No se pudo conectar con el servicio de comentarios. Revisa tu conexión e inténtalo de nuevo.',
        },
        { status: 201, body: { message: 'Feedback received.' } },
    ];
    let step = 0;

    await page.route(`${appUrl}/api/feedback/${projectId}`, async (route) => {
        if (route.request().method() !== 'POST') {
            await route.continue();
            return;
        }

        const next = outcomes[step++];
        if (next?.abort) {
            await route.abort('failed');
            return;
        }

        await route.fulfill({
            status: next.status,
            contentType: 'application/json',
            headers: { 'Access-Control-Allow-Origin': allowedOrigin },
            body: JSON.stringify(next.body),
        });
    });

    // Step 3: Verify each failure maps to localized guidance while preserving all entered inputs.
    for (const outcome of outcomes.slice(0, 5)) {
        await widget.getByRole('button', { name: localeConfig.sendButton }).click();
        const alert = widget.getByRole('alert');
        await expect(alert).toContainText(outcome.expectedText);

        await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveValue(draftMessage);
        await expect(widget.locator('#feedback-category')).toHaveValue('bug');
        await expect(widget.getByRole('textbox', { name: localeConfig.emailLabel })).toHaveValue(draftEmail);
        await expect(widget.getByRole('checkbox', { name: localeConfig.replyConsentLabel })).toBeChecked();
        await expect(widget.getByRole('checkbox', { name: localeConfig.contextLabel })).toBeChecked();
    }

    // Step 4: Verify the final attempt succeeds and "Send another message" resets the composer.
    await widget.getByRole('button', { name: localeConfig.sendButton }).click();
    await expect(widget.getByRole('status')).toContainText(localeConfig.successText);
    await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveCount(0);

    await widget.getByRole('button', { name: localeConfig.sendAnotherButton }).click();
    await expect(widget.getByLabel(localeConfig.messageLabel)).toBeVisible();
    await expect(widget.getByLabel(localeConfig.messageLabel)).toHaveValue('');
    await expect(widget.getByText(localeConfig.initialCounter, { exact: true })).toBeVisible();
    return widget;
}
