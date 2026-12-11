import '../css/app.css';
import { createInertiaApp } from '@inertiajs/vue3';
import { initializeLocale } from './i18n';
import { initializeTheme } from './theme';

initializeLocale();
initializeTheme();
void createInertiaApp();
