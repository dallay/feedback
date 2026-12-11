import assert from 'node:assert/strict';
import { test } from 'node:test';
import { translate } from '../../i18n.ts';
import { replyFailureCallbacks } from './reply-submission.ts';

void test('reply HTTP exceptions show the submission failure message', () => {
    let failures = 0;
    const callbacks = replyFailureCallbacks(() => {
        failures += 1;
    });

    callbacks.onHttpException?.();

    assert.equal(failures, 1);
});

void test('reply network errors show the submission failure message', () => {
    let failures = 0;
    const callbacks = replyFailureCallbacks(() => {
        failures += 1;
    });

    callbacks.onNetworkError?.();

    assert.equal(failures, 1);
});

void test('queued and sent reply statuses use distinct wording in both locales', () => {
    for (const locale of ['en', 'es'] as const) {
        assert.notEqual(translate('feedback.replyStatusQueued', locale), translate('feedback.replyStatusSent', locale));
    }

    assert.match(translate('feedback.replyQueued', 'en'), /queued/i);
    assert.match(translate('feedback.replyQueued', 'es'), /cola/i);
});
