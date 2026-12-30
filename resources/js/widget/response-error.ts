import { currentLocale, translate, translateFieldError, type Locale } from '../i18n.ts';

export interface FeedbackResponseErrors {
    messageError: string;
    emailError: string;
    categoryError: string;
    screenshotError: string;
    requestError: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null;
}

function hasValidationError(payload: Record<string, unknown>, field: string): boolean {
    if (!isRecord(payload.errors) || !Array.isArray(payload.errors[field])) {
        return false;
    }

    const [error] = payload.errors[field];
    return typeof error === 'string';
}

export function resolveFeedbackResponseErrors(
    data: Record<string, unknown>,
    locale: Locale = currentLocale.value,
): FeedbackResponseErrors {
    const messageError = hasValidationError(data, 'message') ? translateFieldError('feedbackMessage', locale) : '';
    const emailError = hasValidationError(data, 'email') ? translateFieldError('feedbackEmail', locale) : '';
    const categoryError = hasValidationError(data, 'category') ? translateFieldError('feedbackCategory', locale) : '';
    const screenshotError = hasValidationError(data, 'screenshot')
        ? translate('widget.screenshotServerInvalid', locale)
        : '';

    let requestError = '';

    if (isRecord(data.errors) && Array.isArray(data.errors.turnstile_token)) {
        requestError = translate('widget.verificationFailed', locale);
    } else if (hasValidationError(data, 'reproduction_context')) {
        requestError = translate('widget.reproductionContextFailed', locale);
    } else if (data.networkError === true) {
        requestError = translate('widget.networkError', locale);
    } else if (data.status === 429 || data.error === 'Too many submissions.') {
        requestError = translate('widget.rateLimited', locale);
    } else if (data.status === 403 || data.error === 'Origin not allowed.') {
        requestError = translate('widget.originNotAllowed', locale);
    } else if (typeof data.status === 'number' && data.status >= 500 && data.status <= 599) {
        requestError = translate('widget.serviceUnavailable', locale);
    } else if (!messageError && !emailError && !categoryError && !screenshotError) {
        requestError = translate('widget.requestFailed', locale);
    }

    return {
        messageError,
        emailError,
        categoryError,
        screenshotError,
        requestError,
    };
}
