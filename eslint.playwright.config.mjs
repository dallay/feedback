import playwright from 'eslint-plugin-playwright';
import { createPlaywrightEslintConfig } from './eslint.playwright.shared.mjs';

export default createPlaywrightEslintConfig({
    playwright,
    ignores: ['**/node_modules/**', 'e2e/host/**'],
    files: ['e2e/**/*.js', 'playwright.config.js'],
    specFiles: ['e2e/**/*.spec.js'],
    legacyFiles: [
        'e2e/beta-waitlist-admin.spec.js',
        'e2e/dashboard-metrics.spec.js',
        'e2e/invitations.spec.js',
        'e2e/project-configuration-confirmations.spec.js',
        'e2e/project-detail-tabs.spec.js',
        'e2e/projects-table.spec.js',
        'e2e/report-triage.spec.js',
        'e2e/webhook-settings.spec.js',
        'e2e/webmcp-native.spec.js',
        'e2e/webmcp-private.spec.js',
        'e2e/widget-smoke.spec.js',
        'e2e/widget-turnstile.spec.js',
        'e2e/workspace-lifecycle.spec.js',
        'e2e/workspace-sidebar.spec.js',
    ],
});
