import assert from 'node:assert/strict';
import test from 'node:test';

void test('accepts only the supported feedback category values', async () => {
    const { isFeedbackCategory } = await import('./category.ts');

    assert.equal(isFeedbackCategory('bug'), true);
    assert.equal(isFeedbackCategory('feature'), true);
    assert.equal(isFeedbackCategory('question'), true);
    assert.equal(isFeedbackCategory('praise'), true);
    assert.equal(isFeedbackCategory(''), false);
    assert.equal(isFeedbackCategory('other'), false);
    assert.equal(isFeedbackCategory(null), false);
});
