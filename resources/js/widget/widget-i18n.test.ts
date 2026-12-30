import assert from 'node:assert/strict';
import test from 'node:test';
import { currentLocale, normalizeLocale, setLocale, t, translateFieldError } from './i18n.ts';

void test('normalizes supported widget locales and falls back to English', () => {
    assert.equal(normalizeLocale('es-MX'), 'es');
    assert.equal(normalizeLocale('en-GB'), 'en');
    assert.equal(normalizeLocale('fr-FR'), 'en');
    assert.equal(normalizeLocale(null), 'en');
    assert.equal(normalizeLocale(undefined), 'en');
});

void test('translates widget copy and field errors in English and Spanish', () => {
    setLocale('en');
    assert.equal(currentLocale.value, 'en');
    assert.equal(t('widget.title'), 'Share feedback');
    assert.equal(t('category.bug'), 'Bug');
    assert.equal(translateFieldError('feedbackEmail'), 'Check the email address and try again.');

    setLocale('es');
    assert.equal(currentLocale.value, 'es');
    assert.equal(t('widget.title'), 'Compartir comentarios');
    assert.equal(t('category.feature'), 'Idea o mejora');
    assert.equal(translateFieldError('feedbackCategory'), 'Elige una categoría de comentarios válida.');
    setLocale('en');
});
