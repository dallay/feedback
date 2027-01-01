import assert from 'node:assert/strict';
import test from 'node:test';
import {
    MAX_ISSUE_LAUNCH_URL_LENGTH,
    buildGitHubIssueLaunchLink,
    buildIssueSummaryMarkdown,
    buildIssueTitle,
    buildLinearIssueLaunchLink,
    type IssueLauncherInput,
} from './issue-launcher.ts';

const baseInput: IssueLauncherInput = {
    projectName: 'Product website',
    feedback: {
        id: 42,
        category: 'bug',
        message: 'The checkout discount field clears itself whenever I switch from monthly to annual billing.',
        created_at: '2026-12-30T10:00:00Z',
    },
    reproductionContext: {
        page_path: '/checkout/billing',
        app_version: 'v2.14.3',
        viewport: { width: 1440, height: 900 },
    },
    duplicateCount: 3,
    hasScreenshot: true,
    reportUrl: 'https://margindrop.example/projects/7/feedback/42',
};

void test('buildIssueTitle prefixes category and caps long messages without breaking emoji', () => {
    const title = buildIssueTitle(baseInput);
    assert.equal(
        title,
        '[Bug] The checkout discount field clears itself whenever I switch from monthly to annual billing.',
    );

    const emojiMessage = '🔥'.repeat(120);
    const truncated = buildIssueTitle({
        feedback: { ...baseInput.feedback, category: null, message: emojiMessage },
    });
    assert.ok(Array.from(truncated).length <= 100);
    assert.ok(truncated.endsWith('…'));
    // Ensure no unpaired UTF-16 surrogates.
    assert.equal(encodeURIComponent(truncated).length > 0, true);
});

void test('buildIssueSummaryMarkdown includes context, duplicates, permalink, and screenshot note without email', () => {
    const summary = buildIssueSummaryMarkdown(baseInput);
    assert.match(summary, /The checkout discount field clears itself/);
    assert.match(summary, /\*\*Category:\*\* Bug/);
    assert.match(summary, /\*\*Duplicate count:\*\* 3 reports/);
    assert.match(summary, /\*\*Page path:\*\* `\/checkout\/billing`/);
    assert.match(summary, /\*\*App version:\*\* `v2\.14\.3`/);
    assert.match(summary, /\*\*Viewport:\*\* 1440 x 900 px/);
    assert.match(summary, /https:\/\/margindrop\.example\/projects\/7\/feedback\/42/);
    assert.match(summary, /private screenshot attachment/i);
    assert.doesNotMatch(summary, /@/);
});

void test('buildGitHubIssueLaunchLink builds an HTTPS GitHub new-issue URL', () => {
    const result = buildGitHubIssueLaunchLink('acme/web-app', baseInput);
    assert.equal(result.truncated, false);
    const parsed = new URL(result.url);
    assert.equal(parsed.origin, 'https://github.com');
    assert.equal(parsed.pathname, '/acme/web-app/issues/new');
    assert.match(parsed.searchParams.get('title') ?? '', /^\[Bug\]/);
    assert.match(parsed.searchParams.get('body') ?? '', /\/checkout\/billing/);
});

void test('buildLinearIssueLaunchLink supports workspace-only and workspace-with-team URLs', () => {
    const withTeam = buildLinearIssueLaunchLink('acme', 'ENG', baseInput);
    const withTeamUrl = new URL(withTeam.url);
    assert.equal(withTeamUrl.origin, 'https://linear.app');
    assert.equal(withTeamUrl.pathname, '/acme/team/ENG/new');
    assert.match(withTeamUrl.searchParams.get('description') ?? '', /Product website/);

    const withoutTeam = buildLinearIssueLaunchLink('acme', null, baseInput);
    const withoutTeamUrl = new URL(withoutTeam.url);
    assert.equal(withoutTeamUrl.pathname, '/acme/new');
});

void test('long multi-byte reports are safely truncated within the URL budget with a notice', () => {
    const longInput: IssueLauncherInput = {
        ...baseInput,
        feedback: {
            ...baseInput.feedback,
            message: 'Error en facturación 🚀 '.repeat(400),
        },
    };

    const fullSummary = buildIssueSummaryMarkdown(longInput);
    assert.ok(fullSummary.length > MAX_ISSUE_LAUNCH_URL_LENGTH);

    const github = buildGitHubIssueLaunchLink('acme/web-app', longInput);
    assert.equal(github.truncated, true);
    assert.ok(github.url.length <= MAX_ISSUE_LAUNCH_URL_LENGTH);

    const parsed = new URL(github.url);
    const body = parsed.searchParams.get('body') ?? '';
    assert.match(body, /Truncated to fit URL length limits/);
    assert.match(body, /Copy issue summary/);
    assert.match(body, /https:\/\/margindrop\.example\/projects\/7\/feedback\/42/);
    // Verify valid UTF-8 / no lone surrogates after decoding.
    assert.equal(encodeURIComponent(body).length > 0, true);
});
