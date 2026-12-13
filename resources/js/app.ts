import '../css/app.css';
import { createInertiaApp } from '@inertiajs/vue3';
import { initializeLocale } from './i18n';
import { captureInvitationFragment } from './invitations/client';
import { initializeTheme } from './theme';

captureInvitationFragment();
initializeLocale();
initializeTheme();
void createInertiaApp();
