import assert from 'node:assert/strict';
import test from 'node:test';
import { translate, type Locale } from '../i18n.ts';
import { resolveFeedbackResponseErrors } from './response-error.ts';

for (const locale of ['en', 'es'] as const satisfies readonly Locale[]) {
    void test(`maps each backend and network failure mode to a distinct ${locale} message`, () => {
        const rateLimited = resolveFeedbackResponseErrors(
            { status: 429, error: 'Too many submissions.', errors: null, message: null, networkError: false },
            locale,
        );
        const originRejected = resolveFeedbackResponseErrors(
            { status: 403, error: 'Origin not allowed.', errors: null, message: null, networkError: false },
            locale,
        );
        const badContext = resolveFeedbackResponseErrors(
            {
                status: 422,
                error: null,
                errors: { reproduction_context: ['Choose a safe reproduction context for a bug report.'] },
                message: null,
                networkError: false,
            },
            locale,
        );
        const serviceOutage = resolveFeedbackResponseErrors(
            {
                status: 503,
                error: 'internal stack trace',
                errors: null,
                message: 'DB timeout 123',
                networkError: false,
            },
            locale,
        );
        const networkFailure = resolveFeedbackResponseErrors(
            { status: null, error: null, errors: null, message: null, networkError: true },
            locale,
        );
        const verificationFailure = resolveFeedbackResponseErrors(
            {
                status: 503,
                error: null,
                errors: { turnstile_token: ['Verification could not be completed.'] },
                message: null,
                networkError: false,
            },
            locale,
        );
        const genericFallback = resolveFeedbackResponseErrors(
            { status: 400, error: 'raw server detail', errors: null, message: 'internal id 999', networkError: false },
            locale,
        );

        assert.equal(rateLimited.requestError, translate('widget.rateLimited', locale));
        assert.equal(originRejected.requestError, translate('widget.originNotAllowed', locale));
        assert.equal(badContext.requestError, translate('widget.reproductionContextFailed', locale));
        assert.equal(serviceOutage.requestError, translate('widget.serviceUnavailable', locale));
        assert.equal(networkFailure.requestError, translate('widget.networkError', locale));
        assert.equal(verificationFailure.requestError, translate('widget.verificationFailed', locale));
        assert.equal(genericFallback.requestError, translate('widget.requestFailed', locale));

        const uniqueMessages = new Set([
            rateLimited.requestError,
            originRejected.requestError,
            badContext.requestError,
            serviceOutage.requestError,
            networkFailure.requestError,
            verificationFailure.requestError,
            genericFallback.requestError,
        ]);
        assert.equal(uniqueMessages.size, 7);

        // Raw server exception text and internal identifiers must never be surfaced.
        assert.doesNotMatch(serviceOutage.requestError, /stack trace|DB timeout|123/);
        assert.doesNotMatch(genericFallback.requestError, /raw server detail|internal id|999/);
    });
}

void test('maps field validation errors without adding a redundant generic request alert', () => {
    const result = resolveFeedbackResponseErrors(
        {
            status: 422,
            error: null,
            errors: {
                message: ['The message field is required.'],
                email: ['The email field must be valid.'],
                category: ['Invalid category.'],
            },
            message: null,
            networkError: false,
        },
        'en',
    );

    assert.equal(result.messageError, translate('error.feedbackMessage', 'en'));
    assert.equal(result.emailError, translate('error.feedbackEmail', 'en'));
    assert.equal(result.categoryError, translate('error.feedbackCategory', 'en'));
    assert.equal(result.screenshotError, '');
    assert.equal(result.requestError, '');
});

void test('maps screenshot validation error without adding a redundant generic request alert', () => {
    const result = resolveFeedbackResponseErrors(
        {
            status: 422,
            error: null,
            errors: {
                screenshot: ['Upload a valid PNG, JPEG, or WebP screenshot up to 5 MiB for bug reports.'],
            },
            message: null,
            networkError: false,
        },
        'en',
    );

    assert.equal(result.screenshotError, translate('error.feedbackScreenshot', 'en'));
    assert.equal(result.requestError, '');
});
