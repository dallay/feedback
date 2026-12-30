import assert from 'node:assert/strict';
import test from 'node:test';
import {
    createStatusUpdateCallbacks,
    statusErrorKeyForHttpStatus,
    type StatusUpdateErrorKey,
} from './status-update.ts';

void test('maps HTTP 429 to rate-limit error and other HTTP failures to generic update error', () => {
    assert.equal(statusErrorKeyForHttpStatus(429), 'feedback.statusRateLimited');
    assert.equal(statusErrorKeyForHttpStatus(500), 'feedback.statusUpdateFailed');
    assert.equal(statusErrorKeyForHttpStatus(404), 'feedback.statusUpdateFailed');
});

void test('tracks pending state and suppresses Inertia modal on HTTP 429 and network failures', () => {
    let pending = false;
    let error: StatusUpdateErrorKey | null = 'feedback.statusUpdateFailed';

    const callbacks = createStatusUpdateCallbacks({
        setPending: (next) => {
            pending = next;
        },
        setError: (next) => {
            error = next;
        },
    });

    callbacks.onStart();
    assert.equal(pending, true);
    assert.equal(error, null);

    assert.equal(callbacks.onHttpException({ status: 429 }), false);
    assert.equal(error, 'feedback.statusRateLimited');

    callbacks.onFinish();
    assert.equal(pending, false);
    assert.equal(error, 'feedback.statusRateLimited');

    callbacks.onStart();
    assert.equal(pending, true);
    assert.equal(error, null);

    assert.equal(callbacks.onNetworkError(), false);
    assert.equal(error, 'feedback.statusUpdateFailed');

    callbacks.onFinish();
    assert.equal(pending, false);
});

void test('clears error on success and sets generic error on validation failure', () => {
    let pending = false;
    let error: StatusUpdateErrorKey | null = 'feedback.statusRateLimited';

    const callbacks = createStatusUpdateCallbacks({
        setPending: (next) => {
            pending = next;
        },
        setError: (next) => {
            error = next;
        },
    });

    callbacks.onStart();
    callbacks.onError();
    assert.equal(error, 'feedback.statusUpdateFailed');
    callbacks.onFinish();
    assert.equal(pending, false);

    callbacks.onStart();
    callbacks.onSuccess();
    callbacks.onFinish();
    assert.equal(error, null);
    assert.equal(pending, false);
});
