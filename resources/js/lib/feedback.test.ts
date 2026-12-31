import assert from 'node:assert/strict';
import test from 'node:test';
import { currentLocale, setLocale } from '../i18n.ts';
import { FEEDBACK_STATUS } from '../types/feedback.ts';
import { categoryLabel, isFeedbackFilter, isFeedbackStatus, statusLabel, statusVariant } from './feedback.ts';

void test('isFeedbackStatus accepts only valid FEEDBACK_STATUS values', () => {
    assert.equal(isFeedbackStatus(FEEDBACK_STATUS.New), true);
    assert.equal(isFeedbackStatus(FEEDBACK_STATUS.InProgress), true);
    assert.equal(isFeedbackStatus(FEEDBACK_STATUS.Resolved), true);

    assert.equal(isFeedbackStatus('all'), false);
    assert.equal(isFeedbackStatus(''), false);
    assert.equal(isFeedbackStatus('open'), false);
    assert.equal(isFeedbackStatus('NEW'), false);
    assert.equal(isFeedbackStatus(null), false);
    assert.equal(isFeedbackStatus(undefined), false);
    assert.equal(isFeedbackStatus(0), false);
    assert.equal(isFeedbackStatus({}), false);
});

void test('isFeedbackFilter accepts all and every FEEDBACK_STATUS value', () => {
    assert.equal(isFeedbackFilter('all'), true);
    assert.equal(isFeedbackFilter(FEEDBACK_STATUS.New), true);
    assert.equal(isFeedbackFilter(FEEDBACK_STATUS.InProgress), true);
    assert.equal(isFeedbackFilter(FEEDBACK_STATUS.Resolved), true);

    assert.equal(isFeedbackFilter(''), false);
    assert.equal(isFeedbackFilter('uncategorized'), false);
    assert.equal(isFeedbackFilter('open'), false);
    assert.equal(isFeedbackFilter(null), false);
    assert.equal(isFeedbackFilter(undefined), false);
    assert.equal(isFeedbackFilter(42), false);
    assert.equal(isFeedbackFilter([]), false);
});

void test('statusVariant maps each feedback status to its badge variant', () => {
    assert.equal(statusVariant(FEEDBACK_STATUS.New), 'default');
    assert.equal(statusVariant(FEEDBACK_STATUS.InProgress), 'outline');
    assert.equal(statusVariant(FEEDBACK_STATUS.Resolved), 'secondary');
});

void test('statusLabel returns translated labels for all statuses', () => {
    const previousLocale = currentLocale.value;

    try {
        setLocale('en', false);
        assert.equal(statusLabel(FEEDBACK_STATUS.New), 'New');
        assert.equal(statusLabel(FEEDBACK_STATUS.InProgress), 'In progress');
        assert.equal(statusLabel(FEEDBACK_STATUS.Resolved), 'Resolved');

        setLocale('es', false);
        assert.equal(statusLabel(FEEDBACK_STATUS.New), 'Nuevo');
        assert.equal(statusLabel(FEEDBACK_STATUS.InProgress), 'En curso');
        assert.equal(statusLabel(FEEDBACK_STATUS.Resolved), 'Resuelto');
    } finally {
        setLocale(previousLocale, false);
    }
});

void test('categoryLabel returns translated labels for all categories and null', () => {
    const previousLocale = currentLocale.value;

    try {
        setLocale('en', false);
        assert.equal(categoryLabel('bug'), 'Bug');
        assert.equal(categoryLabel('feature'), 'Feature request');
        assert.equal(categoryLabel('question'), 'Question');
        assert.equal(categoryLabel('praise'), 'Praise');
        assert.equal(categoryLabel(null), 'Uncategorized');

        setLocale('es', false);
        assert.equal(categoryLabel('bug'), 'Error');
        assert.equal(categoryLabel('feature'), 'Idea o mejora');
        assert.equal(categoryLabel('question'), 'Pregunta');
        assert.equal(categoryLabel('praise'), 'Elogio');
        assert.equal(categoryLabel(null), 'Sin categoría');
    } finally {
        setLocale(previousLocale, false);
    }
});
