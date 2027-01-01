import assert from 'node:assert/strict';
import test from 'node:test';
import { feedbackExportUrl } from './feedback-export.ts';

void test('builds unfiltered dashboard export URLs with only the requested format', () => {
    assert.equal(
        feedbackExportUrl('/dashboard/export', 'csv', { status: 'all', category: 'all', search: '' }),
        '/dashboard/export?format=csv',
    );
    assert.equal(
        feedbackExportUrl('/w/acme/dashboard/export', 'json', { status: 'all', category: 'all', search: '   ' }),
        '/w/acme/dashboard/export?format=json',
    );
});

void test('includes active status, category, and trimmed search filters in export URLs', () => {
    assert.equal(
        feedbackExportUrl('/dashboard/export', 'csv', {
            status: 'in progress',
            category: 'bug',
            search: '  safari timeout  ',
        }),
        '/dashboard/export?format=csv&status=in+progress&category=bug&search=safari+timeout',
    );
    assert.equal(
        feedbackExportUrl('/w/acme/projects/42/export', 'json', {
            status: 'new',
            category: 'uncategorized',
            search: 'maya@acme.io',
        }),
        '/w/acme/projects/42/export?format=json&status=new&category=uncategorized&search=maya%40acme.io',
    );
});
