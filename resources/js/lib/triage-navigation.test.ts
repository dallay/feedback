import assert from 'node:assert/strict';
import test from 'node:test';
import { triageHref, triageReturn } from './triage-navigation.ts';

const workspace = '/w/team-demo';
const dashboard = workspace + '/dashboard';
const project = workspace + '/projects/4';
const report = project + '/feedback/9';

test('a project report returns to the same workspace and preserves project filters and page', () => {
    const query = 'status=new&category=bug&search=a%2Bb%40example.test&page=2';
    const detail = triageHref(report, project + '?' + query + '&tab=appearance', false);
    assert.equal(detail, report + '?' + query);
    assert.deepEqual(triageReturn(detail, project, dashboard), { dashboard: false, href: project + '?' + query });
});

test('a report opened from the workspace inbox preserves its date range and returns there', () => {
    const detail = triageHref(report, dashboard + '?days=7&search=export', true);
    assert.equal(detail, report + '?search=export&days=7&from=inbox');
    assert.deepEqual(triageReturn(detail, project, dashboard), {
        dashboard: true,
        href: dashboard + '?search=export&days=7',
    });
});

test('direct reports default to their project and ignore unrelated query parameters', () => {
    assert.equal(triageHref(report, project, false), report);
    assert.deepEqual(triageReturn(report + '?from=unknown&tracking=ignored&days=90', project, dashboard), {
        dashboard: false,
        href: project,
    });
});
