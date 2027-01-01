import type {
    FeedbackAttachment,
    FeedbackCategory,
    FeedbackMessage,
    ProjectTrackers,
    ReproductionContext,
} from '@/types/feedback';

export const MAX_ISSUE_LAUNCH_URL_LENGTH = 4000;
const MAX_ISSUE_TITLE_CODE_POINTS = 100;

export interface IssueLauncherInput {
    projectName: string;
    feedback: Pick<FeedbackMessage, 'id' | 'message' | 'category' | 'created_at'>;
    reproductionContext: ReproductionContext | null;
    duplicateCount: number;
    hasScreenshot: boolean;
    reportUrl: string;
}

export interface IssueLaunchLink {
    url: string;
    truncated: boolean;
}

function truncateCodePoints(value: string, maxCodePoints: number): string {
    const chars = Array.from(value);
    if (chars.length <= maxCodePoints) {
        return value;
    }
    return `${chars
        .slice(0, Math.max(0, maxCodePoints - 1))
        .join('')
        .trimEnd()}…`;
}

function formatCategory(category: FeedbackCategory | null): string {
    switch (category) {
        case 'bug':
            return 'Bug';
        case 'feature':
            return 'Feature request';
        case 'question':
            return 'Question';
        case 'praise':
            return 'Praise';
        default:
            return 'Uncategorized';
    }
}

export function buildIssueTitle(input: Pick<IssueLauncherInput, 'feedback'>): string {
    const firstLine = input.feedback.message
        .split(/\r?\n/)
        .map((line) => line.trim())
        .find((line) => line.length > 0);
    const prefix = input.feedback.category
        ? `[${formatCategory(input.feedback.category)}]`
        : `[Feedback #${input.feedback.id}]`;
    const summary = firstLine ? `${prefix} ${firstLine}` : `${prefix} Report #${input.feedback.id}`;
    return truncateCodePoints(summary, MAX_ISSUE_TITLE_CODE_POINTS);
}

/**
 * Build the full untruncated markdown payload for an external issue tracker.
 * Visitor email addresses are intentionally excluded to prevent accidental PII disclosure.
 */
export function buildIssueSummaryMarkdown(input: IssueLauncherInput): string {
    const sections: string[] = [];

    sections.push(`## Feedback summary\n\n${input.feedback.message.trim()}`);

    const details: string[] = [
        `- **Project:** ${input.projectName}`,
        `- **Report:** #${input.feedback.id}`,
        `- **Category:** ${formatCategory(input.feedback.category)}`,
        `- **Duplicate count:** ${input.duplicateCount} ${input.duplicateCount === 1 ? 'report' : 'reports'}`,
        `- **Margindrop report:** ${input.reportUrl}`,
    ];
    sections.push(`## Details\n\n${details.join('\n')}`);

    if (input.reproductionContext) {
        const contextLines: string[] = [];
        if (input.reproductionContext.page_path) {
            contextLines.push(`- **Page path:** \`${input.reproductionContext.page_path}\``);
        }
        if (input.reproductionContext.app_version) {
            contextLines.push(`- **App version:** \`${input.reproductionContext.app_version}\``);
        }
        if (input.reproductionContext.viewport) {
            contextLines.push(
                `- **Viewport:** ${input.reproductionContext.viewport.width} x ${input.reproductionContext.viewport.height} px`,
            );
        }
        if (contextLines.length > 0) {
            sections.push(`## Reproduction context\n\n${contextLines.join('\n')}`);
        }
    }

    if (input.hasScreenshot) {
        sections.push(
            `## Screenshot\n\nA private screenshot attachment is available on the Margindrop report (requires workspace authentication): ${input.reportUrl}`,
        );
    }

    return sections.join('\n\n');
}

function buildTruncationNotice(reportUrl: string, hasScreenshot: boolean): string {
    const screenshotSentence = hasScreenshot ? ' A private screenshot is also attached on the Margindrop report.' : '';
    return `\n\n---\n_Truncated to fit URL length limits.${screenshotSentence} View the full report in Margindrop (${reportUrl}) or use "Copy issue summary" in the triage sidebar._`;
}

function encodeUrl(baseUrl: string, title: string, bodyParam: 'body' | 'description', body: string): string {
    const params = new URLSearchParams();
    params.set('title', title);
    params.set(bodyParam, body);
    return `${baseUrl}?${params.toString()}`;
}

function buildCappedIssueUrl(
    baseUrl: string,
    bodyParam: 'body' | 'description',
    input: IssueLauncherInput,
    maxLength: number,
): IssueLaunchLink {
    const title = buildIssueTitle(input);
    const fullBody = buildIssueSummaryMarkdown(input);
    const fullUrl = encodeUrl(baseUrl, title, bodyParam, fullBody);

    if (fullUrl.length <= maxLength) {
        return { url: fullUrl, truncated: false };
    }

    const notice = buildTruncationNotice(input.reportUrl, input.hasScreenshot);
    const chars = Array.from(fullBody);

    // Binary search by Unicode code points so we never split surrogate pairs or UTF-8 sequences.
    let low = 0;
    let high = chars.length;
    let bestUrl = encodeUrl(baseUrl, title, bodyParam, notice.trimStart());

    while (low <= high) {
        const mid = Math.floor((low + high) / 2);
        const prefix = chars.slice(0, mid).join('').trimEnd();
        const candidateBody = prefix.length > 0 ? `${prefix}…${notice}` : notice.trimStart();
        const candidateUrl = encodeUrl(baseUrl, title, bodyParam, candidateBody);
        if (candidateUrl.length <= maxLength) {
            bestUrl = candidateUrl;
            low = mid + 1;
        } else {
            high = mid - 1;
        }
    }

    if (bestUrl.length > maxLength) {
        const minimalNotice = `Truncated. See ${input.reportUrl}`;
        bestUrl = encodeUrl(baseUrl, truncateCodePoints(title, 60), bodyParam, minimalNotice);
    }

    return { url: bestUrl, truncated: true };
}

export function buildGitHubIssueLaunchLink(
    repository: string,
    input: IssueLauncherInput,
    maxLength = MAX_ISSUE_LAUNCH_URL_LENGTH,
): IssueLaunchLink {
    const baseUrl = `https://github.com/${repository}/issues/new`;
    return buildCappedIssueUrl(baseUrl, 'body', input, maxLength);
}

export function buildLinearIssueLaunchLink(
    workspace: string,
    teamKey: string | null,
    input: IssueLauncherInput,
    maxLength = MAX_ISSUE_LAUNCH_URL_LENGTH,
): IssueLaunchLink {
    const baseUrl = teamKey
        ? `https://linear.app/${workspace}/team/${teamKey}/new`
        : `https://linear.app/${workspace}/new`;
    return buildCappedIssueUrl(baseUrl, 'description', input, maxLength);
}

export function hasActiveScreenshot(
    attachment: FeedbackAttachment | null,
    deleted: boolean,
    pendingDeletion: boolean,
): boolean {
    return Boolean(attachment) && !deleted && !pendingDeletion;
}

export function hasConfiguredTrackers(trackers: ProjectTrackers): boolean {
    return Boolean(trackers.github_repository || trackers.linear_workspace);
}
