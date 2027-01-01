<script lang="ts" setup>
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { Link, router, useForm, usePage } from '@inertiajs/vue3';
import { Check, Copy, ExternalLink, Search, X } from '@lucide/vue';
import AppLayout from '@/layouts/AppLayout.vue';
import TriageDisclosure from '@/components/TriageDisclosure.vue';
import {
    buildGitHubIssueLaunchLink,
    buildIssueSummaryMarkdown,
    buildLinearIssueLaunchLink,
    hasActiveScreenshot,
    hasConfiguredTrackers,
} from '@/lib/issue-launcher';
import { triageHref, triageReturn } from '@/lib/triage-navigation';
import { cn } from '@/lib/utils';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Separator } from '@/components/ui/separator';
import { Spinner } from '@/components/ui/spinner';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { replyFailureCallbacks } from './reply-submission';
import {
    FEEDBACK_REPLY_STATUS,
    FEEDBACK_STATUS,
    type FeedbackAttachment,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackNote,
    type FeedbackReply,
    type FeedbackReplyStatus,
    type FeedbackStatus,
    type FeedbackStatusEvent,
    type ProjectTrackers,
    type ReproductionContext,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';
import { formatFileSize } from '@/widget/screenshot';
import { useWorkspacePath } from '@/workspaces/paths';
import { registerTools, type ToolRegistration, type WebMCPTool } from '@/webmcp/register-tools';

const workspacePath = useWorkspacePath();
const page = usePage();

const props = defineProps<{
    projectName: string;
    projectTrackers: ProjectTrackers;
    canConfigureTrackers: boolean;
    feedback: FeedbackMessage;
    attachment: FeedbackAttachment | null;
    reproductionContext: ReproductionContext | null;
    canonicalFeedbackId: number;
    duplicateCount: number;
    relatedFeedback: RelatedFeedback[];
    notes: FeedbackNote[];
    statusEvents: FeedbackStatusEvent[];
    canReply: boolean;
    replySubject: string | null;
    replies: FeedbackReply[];
}>();

const returnToInbox = computed(() =>
    triageReturn(page.url, workspacePath(`/projects/${props.feedback.project_id}`), workspacePath('/dashboard')),
);

function relatedReportHref(feedbackId: number): string {
    return triageHref(
        workspacePath(`/projects/${props.feedback.project_id}/feedback/${feedbackId}`),
        returnToInbox.value.href,
        returnToInbox.value.dashboard,
    );
}

const expandContext = ref(false);
let desktopLayout: MediaQueryList | undefined;

function syncContext(): void {
    expandContext.value = desktopLayout?.matches ?? false;
}

interface RelatedFeedback {
    id: number;
    message: string;
    status: FeedbackStatus;
    created_at: string;
}

interface InertiaToolCallbacks {
    onSuccess: () => void;
    onError: () => void;
    onFinish: () => void;
}

const noteForm = useForm({ body: '' });
const issueLinkForm = useForm({ external_issue_url: props.feedback.external_issue_url ?? '' });
const recentlyLaunchedTracker = ref(false);
const issueSummaryCopied = ref(false);
const issueSummaryCopyError = ref(false);
let issueSummaryCopyTimer: ReturnType<typeof setTimeout> | undefined;
const duplicateForm = useForm({ related_feedback_id: '' });
const duplicateSearchQuery = ref('');
const duplicateCandidates = ref<RelatedFeedback[]>([]);
const duplicatePickerOpen = ref(false);
const duplicateCandidatesLoading = ref(false);
const duplicateCandidatesError = ref(false);
const selectedDuplicateCandidate = ref<RelatedFeedback | null>(null);
const activeCandidateIndex = ref(-1);
const duplicatePickerRef = ref<HTMLElement | null>(null);
let candidateSearchTimer: ReturnType<typeof setTimeout> | undefined;
let candidateAbortController: AbortController | undefined;
let candidateSearchSequence = 0;
const replyForm = useForm({ body: '', idempotency_key: '' });
const replyPreview = ref<string | null>(null);
const replyFormError = ref('');
const replyStatusMessage = ref('');
const deletingAttachment = ref(false);
const attachmentDeleted = ref(false);
const attachmentPendingDeletion = ref(false);
const attachmentDeleteError = ref('');
const isAttachmentPendingDeletion = computed(
    () => Boolean(props.attachment?.pending_deletion) || attachmentPendingDeletion.value,
);
let webMcpRegistration: ToolRegistration | undefined;
const statusKeys: Record<FeedbackStatus, TranslationKey> = {
    [FEEDBACK_STATUS.New]: 'status.new',
    [FEEDBACK_STATUS.InProgress]: 'status.inProgress',
    [FEEDBACK_STATUS.Resolved]: 'status.resolved',
};
const replyStatusKeys: Record<FeedbackReplyStatus, TranslationKey> = {
    [FEEDBACK_REPLY_STATUS.Queued]: 'feedback.replyStatusQueued',
    [FEEDBACK_REPLY_STATUS.Sent]: 'feedback.replyStatusSent',
    [FEEDBACK_REPLY_STATUS.Failed]: 'feedback.replyStatusFailed',
};
const categoryKeys: Record<FeedbackCategory, TranslationKey> = {
    bug: 'category.bug',
    feature: 'category.feature',
    question: 'category.question',
    praise: 'category.praise',
};

const timeline = computed(() =>
    [
        ...props.notes.map((note) => ({ ...note, kind: 'note' as const })),
        ...props.statusEvents.map((event) => ({ ...event, kind: 'status' as const })),
    ].sort((left, right) => left.created_at.localeCompare(right.created_at) || left.id - right.id),
);
const replyBodyError = computed(() => {
    if (replyFormError.value) {
        return replyFormError.value;
    }
    // The reply cap is reported under its own error key so it is not masked
    // by the body-length message below.
    const errors = replyForm.errors as Record<string, string | undefined>;
    if (errors.reply_limit) {
        return t('feedback.replyLimitReached');
    }
    return replyForm.errors.body ? t('feedback.replyBodyInvalid') : '';
});
const replyUrl = computed(() =>
    workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/replies`),
);
const attachmentUrl = computed(() =>
    workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/attachment`),
);
const duplicateGroupUrl = computed(() =>
    workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.canonicalFeedbackId}/duplicates`),
);
const duplicateCandidatesUrl = computed(() => `${duplicateGroupUrl.value}/candidates`);
const isCanonicalFeedback = computed(() => props.feedback.id === props.canonicalFeedbackId);
const trackerSettingsHref = computed(() => workspacePath(`/projects/${props.feedback.project_id}?tab=trackers`));
const reportPermalink = computed(() => {
    const path = workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}`);
    return typeof window === 'undefined' ? path : `${window.location.origin}${path}`;
});
const issueLauncherInput = computed(() => ({
    projectName: props.projectName,
    feedback: props.feedback,
    reproductionContext: props.reproductionContext,
    duplicateCount: props.duplicateCount,
    hasScreenshot: hasActiveScreenshot(props.attachment, attachmentDeleted.value, isAttachmentPendingDeletion.value),
    reportUrl: reportPermalink.value,
}));
const issueSummaryMarkdown = computed(() => buildIssueSummaryMarkdown(issueLauncherInput.value));
const githubLaunchLink = computed(() =>
    props.projectTrackers.github_repository
        ? buildGitHubIssueLaunchLink(props.projectTrackers.github_repository, issueLauncherInput.value)
        : null,
);
const linearLaunchLink = computed(() =>
    props.projectTrackers.linear_workspace
        ? buildLinearIssueLaunchLink(
              props.projectTrackers.linear_workspace,
              props.projectTrackers.linear_team_key,
              issueLauncherInput.value,
          )
        : null,
);
const hasTrackersConfigured = computed(() => hasConfiguredTrackers(props.projectTrackers));
const hasTruncatedLaunchUrl = computed(() =>
    Boolean(githubLaunchLink.value?.truncated || linearLaunchLink.value?.truncated),
);
const linearTargetLabel = computed(
    () => props.projectTrackers.linear_team_key || props.projectTrackers.linear_workspace || '',
);
const trackerLaunchTargets = computed(() => {
    const targets: Array<{
        id: 'github' | 'linear';
        url: string;
        label: string;
        targetLabel: string;
        variant: 'default' | 'outline';
        sublabelClass: string;
    }> = [];
    if (githubLaunchLink.value && props.projectTrackers.github_repository) {
        targets.push({
            id: 'github',
            url: githubLaunchLink.value.url,
            label: t('trackers.createGithub'),
            targetLabel: props.projectTrackers.github_repository,
            variant: 'default',
            sublabelClass: 'opacity-75',
        });
    }
    if (linearLaunchLink.value) {
        targets.push({
            id: 'linear',
            url: linearLaunchLink.value.url,
            label: t('trackers.createLinear'),
            targetLabel: linearTargetLabel.value,
            variant: 'outline',
            sublabelClass: 'text-muted-foreground',
        });
    }
    return targets;
});
const issueUrlPlaceholder = computed(() =>
    props.projectTrackers.github_repository
        ? `https://github.com/${props.projectTrackers.github_repository}/issues/...`
        : t('trackers.urlPlaceholder'),
);
const duplicateListboxVisible = computed(
    () =>
        duplicatePickerOpen.value &&
        !duplicateCandidatesLoading.value &&
        !duplicateCandidatesError.value &&
        duplicateCandidates.value.length > 0,
);
const duplicatePickerStatusMessage = computed(() => {
    if (!duplicatePickerOpen.value) {
        return '';
    }
    if (duplicateCandidatesLoading.value) {
        return t('feedback.duplicateSearching');
    }
    if (!duplicateCandidatesError.value && duplicateCandidates.value.length === 0) {
        return t('feedback.duplicateNoCandidates');
    }
    return '';
});
const activeCandidateId = computed(() => {
    if (!duplicateListboxVisible.value) {
        return undefined;
    }
    const candidate = duplicateCandidates.value[activeCandidateIndex.value];
    return candidate ? `duplicate-candidate-option-${candidate.id}` : undefined;
});

function addNote(callbacks?: InertiaToolCallbacks): void {
    noteForm.post(workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/notes`), {
        preserveScroll: true,
        onSuccess: () => {
            noteForm.reset('body');
            callbacks?.onSuccess();
        },
        onError: callbacks?.onError,
        onFinish: callbacks?.onFinish,
    });
}

function updateStatus(status: unknown, callbacks?: InertiaToolCallbacks): void {
    if (!isFeedbackStatus(status)) {
        return;
    }

    router.patch(
        workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/status`),
        { status },
        { preserveScroll: true, ...callbacks },
    );
}

function saveIssueLink(callbacks?: InertiaToolCallbacks): void {
    issueLinkForm.patch(
        workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/issue-link`),
        {
            preserveScroll: true,
            onSuccess: () => {
                recentlyLaunchedTracker.value = false;
                callbacks?.onSuccess();
            },
            onError: callbacks?.onError,
            onFinish: callbacks?.onFinish,
        },
    );
}

function handleTrackerLaunch(): void {
    recentlyLaunchedTracker.value = true;
    const input = document.getElementById('issue-link');
    if (input instanceof HTMLInputElement) {
        input.focus();
    }
}

async function copyIssueSummary(): Promise<void> {
    issueSummaryCopyError.value = false;
    try {
        await navigator.clipboard.writeText(issueSummaryMarkdown.value);
        issueSummaryCopied.value = true;
        if (issueSummaryCopyTimer !== undefined) {
            clearTimeout(issueSummaryCopyTimer);
        }
        issueSummaryCopyTimer = setTimeout(() => {
            issueSummaryCopied.value = false;
        }, 2000);
    } catch {
        issueSummaryCopied.value = false;
        issueSummaryCopyError.value = true;
    }
}

async function fetchDuplicateCandidates(query: string): Promise<void> {
    candidateAbortController?.abort();
    const controller = new AbortController();
    candidateAbortController = controller;
    const sequence = ++candidateSearchSequence;
    duplicateCandidatesLoading.value = true;
    duplicateCandidatesError.value = false;
    duplicateCandidates.value = [];
    activeCandidateIndex.value = -1;

    const trimmed = query.trim();
    const url = trimmed
        ? `${duplicateCandidatesUrl.value}?q=${encodeURIComponent(trimmed)}`
        : duplicateCandidatesUrl.value;

    try {
        const response = await fetch(url, {
            headers: { Accept: 'application/json' },
            credentials: 'same-origin',
            signal: controller.signal,
        });
        if (!response.ok) {
            throw new Error(`Candidate search failed (${response.status})`);
        }
        const items = (await response.json()) as RelatedFeedback[];
        if (sequence !== candidateSearchSequence) {
            return;
        }
        duplicateCandidates.value = Array.isArray(items) ? items : [];
        activeCandidateIndex.value = duplicateCandidates.value.length > 0 ? 0 : -1;
    } catch (error) {
        if (controller.signal.aborted || sequence !== candidateSearchSequence) {
            return;
        }
        duplicateCandidates.value = [];
        activeCandidateIndex.value = -1;
        duplicateCandidatesError.value = true;
        void error;
    } finally {
        if (sequence === candidateSearchSequence) {
            duplicateCandidatesLoading.value = false;
        }
    }
}

function openDuplicatePicker(): void {
    duplicatePickerOpen.value = true;
    void fetchDuplicateCandidates(duplicateSearchQuery.value);
}

function handleDuplicateSearchInput(value: string | number): void {
    const next = String(value);
    duplicateSearchQuery.value = next;
    selectedDuplicateCandidate.value = null;
    duplicateForm.related_feedback_id = '';
    duplicateForm.clearErrors('related_feedback_id');
    duplicatePickerOpen.value = true;
    candidateAbortController?.abort();
    candidateSearchSequence += 1;
    duplicateCandidatesLoading.value = true;
    duplicateCandidatesError.value = false;
    duplicateCandidates.value = [];
    activeCandidateIndex.value = -1;

    if (candidateSearchTimer !== undefined) {
        clearTimeout(candidateSearchTimer);
    }
    candidateSearchTimer = setTimeout(() => {
        void fetchDuplicateCandidates(next);
    }, 250);
}

function selectDuplicateCandidate(candidate: RelatedFeedback): void {
    selectedDuplicateCandidate.value = candidate;
    duplicateForm.related_feedback_id = String(candidate.id);
    duplicateForm.clearErrors('related_feedback_id');
    duplicateSearchQuery.value = `#${candidate.id}`;
    closeDuplicatePicker();
}

function scrollActiveCandidateIntoView(): void {
    const optionId = activeCandidateId.value;
    if (!optionId) {
        return;
    }
    void nextTick(() => {
        document.getElementById(optionId)?.scrollIntoView({ block: 'nearest' });
    });
}

async function clearSelectedDuplicate(): Promise<void> {
    selectedDuplicateCandidate.value = null;
    duplicateForm.related_feedback_id = '';
    duplicateSearchQuery.value = '';
    duplicateForm.clearErrors('related_feedback_id');
    activeCandidateIndex.value = -1;
    await nextTick();
    const input = duplicatePickerRef.value?.querySelector<HTMLInputElement>('#related-feedback-id');
    if (input) {
        input.focus();
        if (!duplicatePickerOpen.value) {
            openDuplicatePicker();
        }
    } else {
        openDuplicatePicker();
    }
}

function closeDuplicatePicker(): void {
    if (candidateSearchTimer !== undefined) {
        clearTimeout(candidateSearchTimer);
        candidateSearchTimer = undefined;
    }
    candidateAbortController?.abort();
    candidateSearchSequence += 1;
    duplicateCandidatesLoading.value = false;
    duplicatePickerOpen.value = false;
    activeCandidateIndex.value = -1;
}

function moveActiveCandidate(direction: 1 | -1): void {
    if (!duplicatePickerOpen.value) {
        openDuplicatePicker();
        return;
    }
    if (!duplicateListboxVisible.value) {
        return;
    }
    const count = duplicateCandidates.value.length;
    if (count === 0) {
        return;
    }
    if (direction === 1) {
        activeCandidateIndex.value = (activeCandidateIndex.value + 1) % count;
    } else {
        activeCandidateIndex.value = activeCandidateIndex.value <= 0 ? count - 1 : activeCandidateIndex.value - 1;
    }
    scrollActiveCandidateIntoView();
}

function handleDuplicateOptionKeydown(event: KeyboardEvent, candidate: RelatedFeedback): void {
    if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        selectDuplicateCandidate(candidate);
    }
}

function handleDuplicateSearchKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape' || event.key === 'Tab') {
        closeDuplicatePicker();
        return;
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        moveActiveCandidate(event.key === 'ArrowDown' ? 1 : -1);
        return;
    }
    if (event.key === 'Enter' && duplicatePickerOpen.value) {
        event.preventDefault();
        const candidate = duplicateListboxVisible.value
            ? duplicateCandidates.value[activeCandidateIndex.value]
            : undefined;
        if (candidate) {
            selectDuplicateCandidate(candidate);
        }
    }
}

function handleDocumentPointerDown(event: PointerEvent): void {
    if (!duplicatePickerOpen.value || !duplicatePickerRef.value) {
        return;
    }
    if (event.target instanceof Node && !duplicatePickerRef.value.contains(event.target)) {
        closeDuplicatePicker();
    }
}

function linkDuplicate(callbacks?: InertiaToolCallbacks): void {
    duplicateForm.post(duplicateGroupUrl.value, {
        preserveScroll: true,
        onSuccess: () => {
            duplicateForm.reset();
            selectedDuplicateCandidate.value = null;
            duplicateSearchQuery.value = '';
            duplicateCandidates.value = [];
            closeDuplicatePicker();
            callbacks?.onSuccess();
        },
        onError: callbacks?.onError,
        onFinish: callbacks?.onFinish,
    });
}

function unlinkDuplicate(feedbackId: number, callbacks?: InertiaToolCallbacks): void {
    router.delete(`${duplicateGroupUrl.value}/${feedbackId}`, { preserveScroll: true, ...callbacks });
}

function deleteScreenshot(): void {
    if (!props.attachment || deletingAttachment.value) {
        return;
    }

    deletingAttachment.value = true;
    attachmentDeleteError.value = '';
    router.delete(attachmentUrl.value, {
        preserveScroll: true,
        onSuccess: () => {
            attachmentPendingDeletion.value = false;
            attachmentDeleted.value = true;
        },
        onError: () => {
            attachmentDeleteError.value = t('feedback.screenshotDeleteFailed');
        },
        onHttpException: () => {
            attachmentPendingDeletion.value = true;
            attachmentDeleteError.value = t('feedback.screenshotDeleteFailed');
            return false;
        },
        onNetworkError: () => {
            attachmentDeleteError.value = t('feedback.screenshotDeleteFailed');
            return false;
        },
        onFinish: () => {
            deletingAttachment.value = false;
        },
    });
}

function runToolAction(action: (callbacks: InertiaToolCallbacks) => void): Promise<string> {
    return new Promise((resolve) => {
        let completed = false;
        const complete = (message: string) => {
            if (completed) {
                return;
            }

            completed = true;
            resolve(message);
        };

        try {
            action({
                onSuccess: () => complete('Action completed successfully.'),
                onError: () => complete('Action was rejected by validation.'),
                onFinish: () => complete('Action did not complete successfully.'),
            });
        } catch {
            complete('Action could not be completed.');
        }
    });
}

function isToolInput(input: unknown, allowedKeys: readonly string[]): input is Record<string, unknown> {
    return (
        typeof input === 'object' &&
        input !== null &&
        !Array.isArray(input) &&
        Object.keys(input).every((key) => allowedKeys.includes(key))
    );
}

function getOpenFeedback(input: unknown): string {
    if (!isToolInput(input, [])) {
        return 'This tool does not accept input parameters.';
    }

    return JSON.stringify({
        project_name: props.projectName,
        feedback: {
            id: props.feedback.id,
            project_id: props.feedback.project_id,
            canonical_feedback_id: props.canonicalFeedbackId,
            category: props.feedback.category,
            status: props.feedback.status,
            message: props.feedback.message,
            email: props.feedback.email,
            reply_consent_at: props.feedback.reply_consent_at,
            external_issue_url: props.feedback.external_issue_url,
            created_at: props.feedback.created_at,
        },
        reproduction_context: props.reproductionContext,
        duplicate_count: props.duplicateCount,
        related_feedback: props.relatedFeedback,
        notes: props.notes.map(({ id, body, created_at }) => ({ id, body, created_at })),
        status_events: props.statusEvents.map(({ id, previous_status, new_status, created_at }) => ({
            id,
            previous_status,
            new_status,
            created_at,
        })),
        can_reply: props.canReply,
        reply_subject: props.replySubject,
        replies: props.replies.map(({ id, to_email, subject, body, status, failure_detail, created_at }) => ({
            id,
            to_email,
            subject,
            body,
            status,
            failure_detail,
            created_at,
        })),
    });
}

function setFeedbackStatus(input: unknown): Promise<string> | string {
    if (!isToolInput(input, ['status']) || !isFeedbackStatus(input.status)) {
        return 'Invalid status. Choose new, in progress, or resolved.';
    }

    return runToolAction((callbacks) => updateStatus(input.status, callbacks));
}

function addInternalNote(input: unknown): Promise<string> | string {
    if (!isToolInput(input, ['body']) || typeof input.body !== 'string' || !input.body.trim()) {
        return 'A non-empty note body is required.';
    }
    if (input.body.length > 2000) {
        return 'A private note must contain no more than 2,000 characters.';
    }
    if (noteForm.processing) {
        return 'A private note is already being saved.';
    }

    noteForm.body = input.body;
    return runToolAction((callbacks) => addNote(callbacks));
}

function setIssueLink(input: unknown): Promise<string> | string {
    if (!isToolInput(input, ['url']) || typeof input.url !== 'string') {
        return 'A URL string is required.';
    }
    if (input.url.length > 512) {
        return 'The issue URL must contain no more than 512 characters.';
    }
    if (input.url && !isHttpIssueUrl(input.url)) {
        issueLinkForm.setError('external_issue_url', 'Use a valid HTTP or HTTPS issue URL.');
        return 'Use a valid HTTP or HTTPS issue URL.';
    }
    if (issueLinkForm.processing) {
        return 'An issue link is already being saved.';
    }

    issueLinkForm.clearErrors('external_issue_url');
    issueLinkForm.external_issue_url = input.url;
    return runToolAction((callbacks) => saveIssueLink(callbacks));
}

function linkFeedbackDuplicate(input: unknown): Promise<string> | string {
    if (
        !isCanonicalFeedback.value ||
        !isToolInput(input, ['related_feedback_id']) ||
        typeof input.related_feedback_id !== 'number' ||
        !Number.isSafeInteger(input.related_feedback_id) ||
        input.related_feedback_id < 1 ||
        input.related_feedback_id === props.feedback.id
    ) {
        return 'A valid, different feedback ID is required to link a duplicate.';
    }
    if (duplicateForm.processing) {
        return 'A duplicate link is already being saved.';
    }

    duplicateForm.related_feedback_id = String(input.related_feedback_id);
    return runToolAction((callbacks) => linkDuplicate(callbacks));
}

function unlinkFeedbackDuplicate(input: unknown): Promise<string> | string {
    if (
        !isCanonicalFeedback.value ||
        !isToolInput(input, ['related_feedback_id']) ||
        typeof input.related_feedback_id !== 'number' ||
        !Number.isSafeInteger(input.related_feedback_id) ||
        !props.relatedFeedback.some((related) => related.id === input.related_feedback_id)
    ) {
        return 'Only a duplicate already linked to the open feedback can be unlinked.';
    }

    return runToolAction((callbacks) => unlinkDuplicate(input.related_feedback_id as number, callbacks));
}

function isHttpIssueUrl(value: string): boolean {
    try {
        const url = new URL(value);
        return (url.protocol === 'http:' || url.protocol === 'https:') && Boolean(url.hostname);
    } catch {
        return false;
    }
}

function prepareReply(input: unknown): string {
    if (!isToolInput(input, ['body']) || typeof input.body !== 'string' || !input.body.trim()) {
        return 'A non-empty reply body is required.';
    }
    if (input.body.length > 2000) {
        return 'A reply must contain no more than 2,000 characters.';
    }
    if (!props.canReply || !props.replySubject) {
        return 'Reply preparation is unavailable for this feedback.';
    }
    if (replyForm.processing) {
        return 'A reply action is already in progress.';
    }

    replyForm.body = input.body;
    previewReply();
    return replyPreview.value === null
        ? 'The reply preview could not be prepared.'
        : 'Reply preview prepared. No reply was sent.';
}

const feedbackTools: WebMCPTool<unknown>[] = [
    {
        name: 'get_open_feedback',
        description: 'Read the feedback currently open in this authenticated triage view.',
        inputSchema: { type: 'object', properties: {}, additionalProperties: false },
        annotations: { readOnlyHint: true, untrustedContentHint: true },
        execute: getOpenFeedback,
    },
    {
        name: 'set_feedback_status',
        description: 'Set the status of the feedback currently open in this triage view.',
        inputSchema: {
            type: 'object',
            properties: {
                status: {
                    type: 'string',
                    enum: [FEEDBACK_STATUS.New, FEEDBACK_STATUS.InProgress, FEEDBACK_STATUS.Resolved],
                },
            },
            required: ['status'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: true },
        execute: setFeedbackStatus,
    },
    {
        name: 'add_internal_note',
        description: 'Add a private note to the feedback currently open in this triage view.',
        inputSchema: {
            type: 'object',
            properties: { body: { type: 'string', minLength: 1, maxLength: 2000 } },
            required: ['body'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: true },
        execute: addInternalNote,
    },
    {
        name: 'set_issue_link',
        description: 'Save an HTTP or HTTPS issue URL, or clear the external issue link, on the open feedback.',
        inputSchema: {
            type: 'object',
            properties: { url: { type: 'string', maxLength: 512 } },
            required: ['url'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: true },
        execute: setIssueLink,
    },
    {
        name: 'link_duplicate',
        description: 'Link another feedback ID as a duplicate of the open canonical feedback.',
        inputSchema: {
            type: 'object',
            properties: { related_feedback_id: { type: 'integer', minimum: 1 } },
            required: ['related_feedback_id'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: true },
        execute: linkFeedbackDuplicate,
    },
    {
        name: 'unlink_duplicate',
        description: 'Unlink a duplicate that is already related to the open canonical feedback.',
        inputSchema: {
            type: 'object',
            properties: { related_feedback_id: { type: 'integer', minimum: 1 } },
            required: ['related_feedback_id'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: true },
        execute: unlinkFeedbackDuplicate,
    },
    {
        name: 'prepare_reply',
        description: 'Prepare a reply preview for the open feedback. This does not send or queue the reply.',
        inputSchema: {
            type: 'object',
            properties: { body: { type: 'string', minLength: 1, maxLength: 2000 } },
            required: ['body'],
            additionalProperties: false,
        },
        annotations: { consequentialHint: false },
        execute: prepareReply,
    },
];

function clearReplyPreview(): void {
    replyPreview.value = null;
    replyForm.idempotency_key = '';
    replyFormError.value = '';
    replyStatusMessage.value = '';
    replyForm.clearErrors();
}

function previewReply(): void {
    const body = replyForm.body.trim();
    if (!body) {
        replyFormError.value = t('feedback.replyBodyInvalid');
        document.getElementById('feedback-reply-body')?.focus();
        return;
    }

    replyForm.clearErrors();
    replyFormError.value = '';
    replyStatusMessage.value = '';
    replyForm.idempotency_key = window.crypto.randomUUID();
    replyPreview.value = body;
}

function sendReply(): void {
    if (!props.canReply || !replyPreview.value || !replyForm.idempotency_key || replyForm.processing) {
        return;
    }

    replyForm.post(replyUrl.value, {
        preserveScroll: true,
        onSuccess: () => {
            replyStatusMessage.value = t('feedback.replyQueued');
            replyForm.reset();
            replyPreview.value = null;
        },
        ...replyFailureCallbacks(() => {
            replyStatusMessage.value = t('feedback.replySendFailed');
        }),
    });
}

function isFeedbackStatus(status: unknown): status is FeedbackStatus {
    return (
        status === FEEDBACK_STATUS.New || status === FEEDBACK_STATUS.InProgress || status === FEEDBACK_STATUS.Resolved
    );
}

function statusLabel(status: FeedbackStatus): string {
    return t(statusKeys[status]);
}

function statusVariant(status: FeedbackStatus): BadgeVariants['variant'] {
    if (status === FEEDBACK_STATUS.Resolved) {
        return 'secondary';
    }

    return status === FEEDBACK_STATUS.InProgress ? 'outline' : 'default';
}

function replyStatusVariant(status: FeedbackReplyStatus): BadgeVariants['variant'] {
    if (status === FEEDBACK_REPLY_STATUS.Failed) {
        return 'destructive';
    }

    return status === FEEDBACK_REPLY_STATUS.Sent ? 'secondary' : 'outline';
}

function categoryLabel(category: FeedbackCategory | null): string {
    return t(category === null ? 'category.uncategorized' : categoryKeys[category]);
}

onMounted(() => {
    desktopLayout = window.matchMedia('(min-width: 80rem)');
    syncContext();
    desktopLayout.addEventListener('change', syncContext);
    document.addEventListener('pointerdown', handleDocumentPointerDown);
    webMcpRegistration = registerTools(feedbackTools);
});

onUnmounted(() => {
    desktopLayout?.removeEventListener('change', syncContext);
    document.removeEventListener('pointerdown', handleDocumentPointerDown);
    if (candidateSearchTimer !== undefined) {
        clearTimeout(candidateSearchTimer);
    }
    if (issueSummaryCopyTimer !== undefined) {
        clearTimeout(issueSummaryCopyTimer);
    }
    candidateAbortController?.abort();
    webMcpRegistration?.dispose();
});
</script>

<template>
    <AppLayout
        :description="`${props.projectName} · ${t('feedback.privateDetails')}`"
        :title="t('feedback.triageTitle')"
    >
        <div class="flex flex-col gap-6">
            <Button as-child class="w-fit px-0" variant="ghost">
                <Link :href="returnToInbox.href"
                    >{{ t(returnToInbox.dashboard ? 'feedback.backToInbox' : 'feedback.backToProject') }}
                </Link>
            </Button>

            <div class="grid min-w-0 items-start gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(17rem,0.65fr)]">
                <div class="flex min-w-0 flex-col gap-4">
                    <Card data-tour="feedback-detail" size="sm">
                        <CardHeader class="gap-3 sm:flex-row sm:items-start sm:justify-between">
                            <div class="flex flex-col gap-1">
                                <CardTitle class="break-all"
                                    >{{ props.feedback.email || t('feedback.anonymous') }}
                                </CardTitle>
                                <CardDescription class="wrap-anywhere">
                                    {{ t('feedback.duplicateReport') }} #{{ props.feedback.id }} ·
                                    {{ props.projectName }}
                                    ·
                                    {{ formatDate(props.feedback.created_at) }}
                                </CardDescription>
                            </div>
                            <div class="flex flex-wrap items-center gap-2">
                                <Badge variant="outline">{{ categoryLabel(props.feedback.category) }}</Badge>
                                <Badge :variant="statusVariant(props.feedback.status)"
                                    >{{ statusLabel(props.feedback.status) }}
                                </Badge>
                            </div>
                        </CardHeader>
                        <CardContent>
                            <p class="whitespace-pre-wrap wrap-anywhere leading-6">{{ props.feedback.message }}</p>
                        </CardContent>
                        <CardFooter class="flex flex-wrap items-center justify-between gap-3">
                            <ToggleGroup
                                :aria-label="`${t('feedback.statusFor')} ${props.feedback.id}`"
                                :model-value="props.feedback.status"
                                size="sm"
                                type="single"
                                variant="outline"
                                @update:model-value="updateStatus"
                            >
                                <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress"
                                    >{{ t('status.inProgress') }}
                                </ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved"
                                    >{{ t('status.resolved') }}
                                </ToggleGroupItem>
                            </ToggleGroup>
                        </CardFooter>
                    </Card>

                    <Card v-if="props.attachment || attachmentDeleted" size="sm">
                        <CardHeader class="gap-3 sm:flex-row sm:items-start sm:justify-between">
                            <div class="flex flex-col gap-1">
                                <CardTitle>{{ t('feedback.screenshotTitle') }}</CardTitle>
                                <CardDescription v-if="props.attachment">
                                    {{ props.attachment.mime_type }} · {{ formatFileSize(props.attachment.byte_size) }}
                                    <template v-if="props.attachment.width && props.attachment.height">
                                        · {{ props.attachment.width }} × {{ props.attachment.height }} px
                                    </template>
                                </CardDescription>
                            </div>
                            <Button
                                v-if="props.attachment"
                                type="button"
                                variant="destructive"
                                size="sm"
                                class="w-fit shrink-0"
                                :disabled="deletingAttachment"
                                @click="deleteScreenshot"
                            >
                                {{
                                    deletingAttachment
                                        ? t('feedback.screenshotDeleting')
                                        : isAttachmentPendingDeletion
                                          ? t('feedback.screenshotRetryDelete')
                                          : t('feedback.screenshotDelete')
                                }}
                            </Button>
                        </CardHeader>
                        <CardContent class="flex flex-col gap-3">
                            <img
                                v-if="props.attachment && !isAttachmentPendingDeletion"
                                :src="attachmentUrl"
                                :alt="t('feedback.screenshotAlt')"
                                class="max-h-[28rem] w-full rounded-md border bg-muted/30 object-contain"
                            />
                            <Alert v-else-if="props.attachment && isAttachmentPendingDeletion" variant="destructive">
                                <AlertDescription>{{ t('feedback.screenshotPendingDeletion') }}</AlertDescription>
                            </Alert>
                            <output
                                v-else-if="attachmentDeleted"
                                aria-live="polite"
                                class="text-sm text-muted-foreground"
                            >
                                {{ t('feedback.screenshotDeleted') }}
                            </output>
                            <Alert v-if="attachmentDeleteError && !isAttachmentPendingDeletion" variant="destructive">
                                <AlertDescription>{{ attachmentDeleteError }}</AlertDescription>
                            </Alert>
                        </CardContent>
                    </Card>

                    <Card v-if="props.canReply || props.replies.length > 0" size="sm">
                        <CardHeader>
                            <CardTitle id="feedback-reply-title">{{ t('feedback.replyTitle') }}</CardTitle>
                            <CardDescription v-if="props.canReply"
                                >{{ t('feedback.replyDescription') }}
                            </CardDescription>
                            <CardDescription v-else>{{ t('feedback.replyUnavailable') }}</CardDescription>
                        </CardHeader>
                        <CardContent class="flex flex-col gap-5">
                            <form
                                v-if="props.canReply"
                                :action="replyUrl"
                                aria-labelledby="feedback-reply-title"
                                class="flex flex-col gap-4"
                                method="post"
                                @submit.prevent="previewReply"
                            >
                                <FieldGroup>
                                    <Field :data-invalid="replyBodyError ? 'true' : undefined">
                                        <FieldLabel for="feedback-reply-body">{{ t('feedback.replyBody') }}</FieldLabel>
                                        <Textarea
                                            id="feedback-reply-body"
                                            v-model="replyForm.body"
                                            :aria-describedby="replyBodyError ? 'feedback-reply-body-error' : undefined"
                                            :aria-invalid="Boolean(replyBodyError)"
                                            :aria-label="t('feedback.replyBody')"
                                            :placeholder="t('feedback.replyBodyPlaceholder')"
                                            maxlength="2000"
                                            name="body"
                                            required
                                            @update:model-value="clearReplyPreview"
                                        />
                                        <FieldError v-if="replyBodyError" id="feedback-reply-body-error" role="alert">
                                            {{ replyBodyError }}
                                        </FieldError>
                                    </Field>
                                </FieldGroup>
                                <input :value="replyForm.idempotency_key" name="idempotency_key" type="hidden" />
                                <Button :disabled="replyForm.processing" type="submit" variant="outline">
                                    {{ t('feedback.replyPreviewAction') }}
                                </Button>
                            </form>

                            <output v-if="replyStatusMessage" aria-live="polite" class="text-sm">
                                {{ replyStatusMessage }}
                            </output>

                            <section
                                v-if="replyPreview !== null && props.replySubject"
                                aria-labelledby="feedback-reply-preview-title"
                                class="flex flex-col gap-4 rounded-lg border p-4"
                            >
                                <h3 id="feedback-reply-preview-title" class="font-medium">
                                    {{ t('feedback.replyPreviewTitle') }}
                                </h3>
                                <dl class="flex flex-col gap-2 text-sm">
                                    <div class="flex flex-col gap-1 sm:flex-row sm:gap-2">
                                        <dt class="font-medium">{{ t('feedback.replyTo') }}</dt>
                                        <dd class="break-all">{{ props.feedback.email }}</dd>
                                    </div>
                                    <div class="flex flex-col gap-1 sm:flex-row sm:gap-2">
                                        <dt class="font-medium">{{ t('feedback.replySubject') }}</dt>
                                        <dd>{{ props.replySubject }}</dd>
                                    </div>
                                </dl>
                                <p class="whitespace-pre-wrap wrap-anywhere leading-6">{{ replyPreview }}</p>
                                <p class="whitespace-pre-wrap wrap-anywhere text-sm text-muted-foreground">
                                    {{ t('feedback.replyFooter') }}
                                </p>
                                <Button :disabled="replyForm.processing" type="button" @click="sendReply">
                                    {{ replyForm.processing ? t('feedback.replySending') : t('feedback.replySend') }}
                                </Button>
                            </section>

                            <section v-if="props.replies.length > 0" aria-labelledby="feedback-reply-history-title">
                                <h3 id="feedback-reply-history-title" class="mb-3 font-medium">
                                    {{ t('feedback.replyHistory') }}
                                </h3>
                                <ol class="flex flex-col gap-4">
                                    <li
                                        v-for="reply in props.replies"
                                        :key="reply.id"
                                        class="flex flex-col gap-2 rounded-lg border p-4"
                                    >
                                        <div class="flex flex-wrap items-center justify-between gap-2">
                                            <Badge :variant="replyStatusVariant(reply.status)">
                                                {{ t(replyStatusKeys[reply.status]) }}
                                            </Badge>
                                            <time :datetime="reply.created_at" class="text-sm text-muted-foreground">
                                                {{ formatDate(reply.created_at) }}
                                            </time>
                                        </div>
                                        <p class="break-all text-sm">
                                            {{ t('feedback.replyTo') }}: {{ reply.to_email }}
                                        </p>
                                        <p class="text-sm font-medium">{{ reply.subject }}</p>
                                        <p class="whitespace-pre-wrap wrap-anywhere leading-6">{{ reply.body }}</p>
                                        <p v-if="reply.failure_detail" class="text-sm text-destructive">
                                            {{ reply.failure_detail }}
                                        </p>
                                    </li>
                                </ol>
                            </section>
                        </CardContent>
                    </Card>

                    <Card size="sm">
                        <CardHeader>
                            <CardTitle>{{ t('feedback.addPrivateNote') }}</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <form class="flex flex-col gap-4" @submit.prevent="addNote()">
                                <FieldGroup>
                                    <Field :data-invalid="noteForm.errors.body ? 'true' : undefined">
                                        <FieldLabel for="private-note">{{ t('feedback.noteLabel') }}</FieldLabel>
                                        <Textarea
                                            id="private-note"
                                            v-model="noteForm.body"
                                            :aria-invalid="Boolean(noteForm.errors.body)"
                                            :aria-label="t('feedback.noteLabel')"
                                            maxlength="2000"
                                            required
                                        />
                                        <FieldError v-if="noteForm.errors.body">{{ noteForm.errors.body }}</FieldError>
                                    </Field>
                                </FieldGroup>
                                <Button :disabled="noteForm.processing" type="submit">
                                    {{ t('feedback.saveNote') }}
                                </Button>
                            </form>
                        </CardContent>
                    </Card>
                </div>
                <aside
                    :aria-label="t('feedback.reportContext')"
                    class="flex min-w-0 flex-col gap-3 xl:col-start-2 xl:row-span-2 xl:row-start-1"
                >
                    <TriageDisclosure
                        :title="t('feedback.reproductionContext')"
                        :expanded="expandContext"
                        v-if="props.reproductionContext"
                    >
                        <dl class="grid gap-4 text-sm">
                            <div>
                                <dt class="font-medium">{{ t('feedback.reproductionPagePath') }}</dt>
                                <dd v-if="props.reproductionContext.page_path" class="break-all">
                                    {{ props.reproductionContext.page_path }}
                                </dd>
                                <dd v-else>{{ t('feedback.reproductionPathOmitted') }}</dd>
                            </div>
                            <div v-if="props.reproductionContext.app_version">
                                <dt class="font-medium">{{ t('feedback.reproductionAppVersion') }}</dt>
                                <dd class="break-all">{{ props.reproductionContext.app_version }}</dd>
                            </div>
                            <div v-if="props.reproductionContext.viewport">
                                <dt class="font-medium">{{ t('feedback.reproductionViewport') }}</dt>
                                <dd>
                                    {{ props.reproductionContext.viewport.width }} ×
                                    {{ props.reproductionContext.viewport.height }} px
                                </dd>
                            </div>
                        </dl>
                    </TriageDisclosure>
                    <TriageDisclosure
                        :title="t('trackers.cardTitle')"
                        :badge="t('trackers.primaryBadge')"
                        :highlighted="true"
                        :expanded="expandContext"
                    >
                        <div class="flex flex-col gap-4">
                            <div v-if="hasTrackersConfigured" class="flex flex-col gap-2.5">
                                <Button
                                    v-for="target in trackerLaunchTargets"
                                    :key="target.id"
                                    as-child
                                    class="w-full justify-between"
                                    :variant="target.variant"
                                >
                                    <a
                                        :href="target.url"
                                        rel="noopener noreferrer"
                                        target="_blank"
                                        @click="handleTrackerLaunch"
                                    >
                                        <span class="flex min-w-0 items-center gap-2">
                                            <span class="shrink-0">{{ target.label }}</span>
                                            <span :class="cn('truncate text-xs', target.sublabelClass)">
                                                {{ target.targetLabel }}
                                            </span>
                                        </span>
                                        <ExternalLink aria-hidden="true" data-icon="inline-end" />
                                    </a>
                                </Button>
                            </div>
                            <div v-else class="flex flex-col gap-2.5 rounded-lg border bg-muted/40 p-3">
                                <p class="text-xs leading-5 text-muted-foreground">
                                    {{ t('trackers.notConfigured') }}
                                </p>
                                <Button
                                    v-if="props.canConfigureTrackers"
                                    as-child
                                    class="w-fit"
                                    size="sm"
                                    variant="outline"
                                >
                                    <Link :href="trackerSettingsHref">
                                        {{ t('trackers.configureLink') }}
                                    </Link>
                                </Button>
                                <p v-else class="text-xs text-muted-foreground">
                                    {{ t('trackers.askOwner') }}
                                </p>
                            </div>

                            <div class="flex flex-col gap-1.5">
                                <Button
                                    class="-ml-2 w-fit text-muted-foreground hover:text-foreground"
                                    size="sm"
                                    type="button"
                                    variant="ghost"
                                    @click="copyIssueSummary"
                                >
                                    <Check v-if="issueSummaryCopied" aria-hidden="true" data-icon="inline-start" />
                                    <Copy v-else aria-hidden="true" data-icon="inline-start" />
                                    {{ issueSummaryCopied ? t('trackers.copiedSummary') : t('trackers.copySummary') }}
                                </Button>
                                <output v-if="issueSummaryCopyError" class="block text-xs text-destructive">
                                    {{ t('trackers.copyFailed') }}
                                </output>
                                <p class="text-xs text-muted-foreground">
                                    {{ t('trackers.privacyNote') }}
                                </p>
                                <p v-if="hasTruncatedLaunchUrl" class="text-xs text-muted-foreground">
                                    {{ t('trackers.truncatedNote') }}
                                </p>
                            </div>

                            <Separator />

                            <form
                                :class="
                                    cn(
                                        'flex flex-col gap-3 rounded-lg transition-all',
                                        recentlyLaunchedTracker && 'bg-muted/40 p-3 ring-2 ring-primary/25',
                                    )
                                "
                                @submit.prevent="saveIssueLink()"
                            >
                                <output v-if="recentlyLaunchedTracker" class="block text-xs text-muted-foreground">
                                    {{ t('trackers.pastePrompt') }}
                                </output>
                                <FieldGroup>
                                    <Field :data-invalid="issueLinkForm.errors.external_issue_url ? 'true' : undefined">
                                        <FieldLabel for="issue-link">{{ t('feedback.issueUrlLabel') }}</FieldLabel>
                                        <Input
                                            id="issue-link"
                                            v-model="issueLinkForm.external_issue_url"
                                            :aria-invalid="Boolean(issueLinkForm.errors.external_issue_url)"
                                            :aria-label="t('feedback.issueUrlLabel')"
                                            :placeholder="issueUrlPlaceholder"
                                            maxlength="512"
                                            type="url"
                                        />
                                        <FieldError v-if="issueLinkForm.errors.external_issue_url">
                                            {{ issueLinkForm.errors.external_issue_url }}
                                        </FieldError>
                                    </Field>
                                </FieldGroup>
                                <Button
                                    :disabled="issueLinkForm.processing"
                                    class="w-full"
                                    type="submit"
                                    variant="outline"
                                >
                                    {{ t('feedback.saveIssueLink') }}
                                </Button>
                                <a
                                    v-if="props.feedback.external_issue_url"
                                    :href="props.feedback.external_issue_url"
                                    class="break-all text-sm text-primary underline underline-offset-4"
                                    rel="noopener noreferrer"
                                    target="_blank"
                                >
                                    {{ props.feedback.external_issue_url }}
                                </a>
                            </form>
                        </div>
                    </TriageDisclosure>
                    <TriageDisclosure
                        :title="t('feedback.duplicateGroup')"
                        :expanded="expandContext"
                        :description="`${t('feedback.duplicateCount')}: ${props.duplicateCount}`"
                        ><div class="flex flex-col gap-3">
                            <p v-if="props.relatedFeedback.length === 0" class="text-sm text-muted-foreground">
                                {{ t('feedback.duplicateEmpty') }}
                            </p>
                            <ol v-else class="flex flex-col gap-3">
                                <li
                                    v-for="related in props.relatedFeedback"
                                    :key="related.id"
                                    class="flex flex-col gap-2 rounded-lg border p-4"
                                >
                                    <div class="flex flex-wrap items-center justify-between gap-2">
                                        <Link
                                            :href="relatedReportHref(related.id)"
                                            class="font-medium text-primary underline underline-offset-4"
                                        >
                                            {{ t('feedback.duplicateReport') }} #{{ related.id }}
                                        </Link>
                                        <div class="flex items-center gap-2">
                                            <Badge :variant="statusVariant(related.status)"
                                                >{{ statusLabel(related.status) }}
                                            </Badge>
                                            <time :datetime="related.created_at" class="text-sm text-muted-foreground">
                                                {{ formatDate(related.created_at) }}
                                            </time>
                                        </div>
                                    </div>
                                    <p class="whitespace-pre-wrap break-words text-sm leading-6">
                                        {{ related.message }}
                                    </p>
                                    <Button
                                        v-if="isCanonicalFeedback"
                                        class="w-fit"
                                        type="button"
                                        variant="ghost"
                                        @click="unlinkDuplicate(related.id)"
                                    >
                                        {{ t('feedback.unlinkDuplicate') }}
                                    </Button>
                                </li>
                            </ol>

                            <form
                                v-if="isCanonicalFeedback"
                                class="flex flex-col gap-4"
                                @submit.prevent="linkDuplicate()"
                            >
                                <FieldGroup>
                                    <Field
                                        :data-invalid="duplicateForm.errors.related_feedback_id ? 'true' : undefined"
                                    >
                                        <FieldLabel for="related-feedback-id"
                                            >{{ t('feedback.duplicateIdLabel') }}
                                        </FieldLabel>
                                        <div ref="duplicatePickerRef" class="relative">
                                            <output class="sr-only" aria-live="polite" aria-atomic="true">
                                                {{ duplicatePickerStatusMessage }}
                                            </output>
                                            <div class="relative flex items-center">
                                                <Search
                                                    aria-hidden="true"
                                                    class="pointer-events-none absolute left-3 text-muted-foreground"
                                                    :size="16"
                                                />
                                                <Input
                                                    id="related-feedback-id"
                                                    :aria-activedescendant="activeCandidateId"
                                                    aria-autocomplete="list"
                                                    :aria-controls="
                                                        duplicateListboxVisible
                                                            ? 'duplicate-candidate-listbox'
                                                            : undefined
                                                    "
                                                    :aria-describedby="
                                                        duplicateForm.errors.related_feedback_id
                                                            ? 'related-feedback-id-error'
                                                            : undefined
                                                    "
                                                    :aria-expanded="duplicatePickerOpen"
                                                    :aria-invalid="Boolean(duplicateForm.errors.related_feedback_id)"
                                                    :aria-label="t('feedback.duplicateIdLabel')"
                                                    autocomplete="off"
                                                    class="pl-9"
                                                    :model-value="duplicateSearchQuery"
                                                    :placeholder="t('feedback.duplicateSearchPlaceholder')"
                                                    role="combobox"
                                                    type="text"
                                                    @focus="openDuplicatePicker"
                                                    @keydown="handleDuplicateSearchKeydown"
                                                    @update:model-value="handleDuplicateSearchInput"
                                                />
                                            </div>

                                            <div
                                                v-if="duplicatePickerOpen"
                                                class="absolute inset-x-0 top-full z-20 mt-1 max-h-72 overflow-y-auto rounded-lg border bg-popover text-popover-foreground shadow-md"
                                            >
                                                <div
                                                    v-if="duplicateCandidatesLoading"
                                                    class="flex items-center gap-2 px-3 py-3 text-sm text-muted-foreground"
                                                >
                                                    <Spinner aria-hidden="true" role="presentation" />
                                                    <span>{{ t('feedback.duplicateSearching') }}</span>
                                                </div>
                                                <p
                                                    v-else-if="duplicateCandidatesError"
                                                    class="px-3 py-3 text-sm text-destructive"
                                                    role="alert"
                                                >
                                                    {{ t('feedback.duplicateSearchFailed') }}
                                                </p>
                                                <p
                                                    v-else-if="duplicateCandidates.length === 0"
                                                    class="px-3 py-3 text-sm text-muted-foreground"
                                                >
                                                    {{ t('feedback.duplicateNoCandidates') }}
                                                </p>
                                                <ul
                                                    v-else
                                                    id="duplicate-candidate-listbox"
                                                    :aria-label="t('feedback.duplicateIdLabel')"
                                                    class="divide-y"
                                                    role="listbox"
                                                >
                                                    <li
                                                        v-for="(candidate, index) in duplicateCandidates"
                                                        :id="`duplicate-candidate-option-${candidate.id}`"
                                                        :key="candidate.id"
                                                        :aria-selected="selectedDuplicateCandidate?.id === candidate.id"
                                                        :class="
                                                            cn(
                                                                'flex w-full cursor-pointer flex-col gap-1.5 px-3 py-2.5 text-left text-sm transition-colors hover:bg-accent hover:text-accent-foreground',
                                                                index === activeCandidateIndex &&
                                                                    'bg-accent text-accent-foreground ring-2 ring-inset ring-ring',
                                                            )
                                                        "
                                                        role="option"
                                                        @click="selectDuplicateCandidate(candidate)"
                                                        @keydown="handleDuplicateOptionKeydown($event, candidate)"
                                                        @mousedown.prevent
                                                        @mouseenter="activeCandidateIndex = index"
                                                    >
                                                        <div class="flex flex-wrap items-center justify-between gap-2">
                                                            <span class="font-mono text-xs font-semibold">
                                                                #{{ candidate.id }}
                                                            </span>
                                                            <div class="flex items-center gap-1.5">
                                                                <Badge :variant="statusVariant(candidate.status)">
                                                                    {{ statusLabel(candidate.status) }}
                                                                </Badge>
                                                                <time
                                                                    :datetime="candidate.created_at"
                                                                    class="text-xs text-muted-foreground"
                                                                >
                                                                    {{ formatDate(candidate.created_at) }}
                                                                </time>
                                                            </div>
                                                        </div>
                                                        <p class="line-clamp-2 wrap-anywhere text-xs leading-5">
                                                            {{ candidate.message }}
                                                        </p>
                                                    </li>
                                                </ul>
                                            </div>
                                        </div>

                                        <div
                                            v-if="selectedDuplicateCandidate"
                                            class="flex items-start justify-between gap-2 rounded-lg border bg-muted/40 p-3 text-sm"
                                        >
                                            <div class="flex min-w-0 flex-col gap-1">
                                                <div class="flex flex-wrap items-center gap-2">
                                                    <Badge variant="outline" class="font-mono">
                                                        #{{ selectedDuplicateCandidate.id }}
                                                    </Badge>
                                                    <Badge :variant="statusVariant(selectedDuplicateCandidate.status)">
                                                        {{ statusLabel(selectedDuplicateCandidate.status) }}
                                                    </Badge>
                                                    <time
                                                        :datetime="selectedDuplicateCandidate.created_at"
                                                        class="text-xs text-muted-foreground"
                                                    >
                                                        {{ formatDate(selectedDuplicateCandidate.created_at) }}
                                                    </time>
                                                </div>
                                                <p class="line-clamp-2 wrap-anywhere text-xs leading-5">
                                                    {{ selectedDuplicateCandidate.message }}
                                                </p>
                                            </div>
                                            <Button
                                                :aria-label="t('feedback.duplicateClearSelection')"
                                                size="icon-sm"
                                                type="button"
                                                variant="ghost"
                                                @click="clearSelectedDuplicate"
                                            >
                                                <X data-icon="inline-start" />
                                            </Button>
                                        </div>

                                        <FieldError
                                            v-if="duplicateForm.errors.related_feedback_id"
                                            id="related-feedback-id-error"
                                        >
                                            {{ duplicateForm.errors.related_feedback_id }}
                                        </FieldError>
                                    </Field>
                                </FieldGroup>
                                <Button
                                    :disabled="duplicateForm.processing || !duplicateForm.related_feedback_id"
                                    type="submit"
                                    variant="outline"
                                >
                                    {{ t('feedback.linkDuplicate') }}
                                </Button>
                            </form>

                            <p v-else class="text-sm text-muted-foreground">
                                {{ t('feedback.duplicateMember') }}
                                <Link
                                    :href="relatedReportHref(props.canonicalFeedbackId)"
                                    class="text-primary underline underline-offset-4"
                                >
                                    {{ t('feedback.viewCanonical') }} #{{ props.canonicalFeedbackId }}
                                </Link>
                            </p>
                        </div>
                    </TriageDisclosure>
                </aside>
                <section aria-labelledby="triage-timeline-title" class="min-w-0 space-y-3 xl:col-start-1">
                    <h2 id="triage-timeline-title" class="text-lg font-medium">{{ t('feedback.timeline') }}</h2>
                    <p v-if="timeline.length === 0" class="text-sm text-muted-foreground">
                        {{ t('feedback.timelineEmpty') }}
                    </p>
                    <ol v-else class="divide-y rounded-xl border bg-card">
                        <li v-for="item in timeline" :key="`${item.kind}-${item.id}`" class="space-y-2 px-4 py-3">
                            <div class="flex flex-wrap items-baseline justify-between gap-2 text-sm">
                                <h3 class="font-medium">
                                    {{ item.kind === 'note' ? t('feedback.privateNote') : t('feedback.statusChanged') }}
                                </h3>
                                <time :datetime="item.created_at" class="text-xs text-muted-foreground">
                                    {{ formatDate(item.created_at) }}
                                </time>
                            </div>
                            <p v-if="item.kind === 'note'" class="whitespace-pre-wrap wrap-anywhere leading-6">
                                {{ item.body }}
                            </p>
                            <p v-else class="text-sm">
                                {{ statusLabel(item.previous_status) }} → {{ statusLabel(item.new_status) }}
                            </p>
                        </li>
                    </ol>
                </section>
            </div>
        </div>
    </AppLayout>
</template>
