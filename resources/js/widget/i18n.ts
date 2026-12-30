import { ref } from 'vue';
import { widgetMessages } from './messages.ts';

export type Locale = 'en' | 'es';
export type WidgetTranslationKey = keyof typeof widgetMessages;
export type WidgetFieldError = 'feedbackMessage' | 'feedbackEmail' | 'feedbackCategory' | 'feedbackScreenshot';

const fieldErrorKeys: Record<WidgetFieldError, WidgetTranslationKey> = {
    feedbackMessage: 'error.feedbackMessage',
    feedbackEmail: 'error.feedbackEmail',
    feedbackCategory: 'error.feedbackCategory',
    feedbackScreenshot: 'error.feedbackScreenshot',
};

export const currentLocale = ref<Locale>('en');

export function normalizeLocale(value: string | null | undefined): Locale {
    const language = value?.toLowerCase().split(/[-_]/, 1)[0];
    return language === 'es' ? 'es' : 'en';
}

export function setLocale(next: Locale, _persist = false): void {
    currentLocale.value = next;

    if (typeof document !== 'undefined') {
        document.documentElement.lang = next;
    }
}

export function t(key: WidgetTranslationKey, locale: Locale = currentLocale.value): string {
    return widgetMessages[key][locale === 'en' ? 0 : 1];
}

export const translate = t;

export function translateFieldError(field: WidgetFieldError, locale: Locale = currentLocale.value): string {
    return t(fieldErrorKeys[field], locale);
}
