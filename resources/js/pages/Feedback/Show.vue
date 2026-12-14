<script setup lang="ts">
import { computed, ref } from 'vue';
import { Link, router, useForm } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { replyFailureCallbacks } from './reply-submission';
import {
    FEEDBACK_STATUS,
    FEEDBACK_REPLY_STATUS,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackNote,
    type FeedbackReply,
    type FeedbackReplyStatus,
    type FeedbackStatus,
    type FeedbackStatusEvent,
    type ReproductionContext,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const props = defineProps<{
    projectName: string;
    feedback: FeedbackMessage;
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

interface RelatedFeedback {
    id: number;
    message: string;
    status: FeedbackStatus;
    created_at: string;
}

const noteForm = useForm({ body: '' });
const issueLinkForm = useForm({ external_issue_url: props.feedback.external_issue_url ?? '' });
const duplicateForm = useForm({ related_feedback_id: '' });
const replyForm = useForm({ body: '', idempotency_key: '' });
const replyPreview = ref<string | null>(null);
const replyFormError = ref('');
const replyStatusMessage = ref('');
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
const replyBodyError = computed(
    () => replyFormError.value || (replyForm.errors.body ? t('feedback.replyBodyInvalid') : ''),
);
const replyUrl = computed(() =>
    workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/replies`),
);
const duplicateGroupUrl = computed(() =>
    workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.canonicalFeedbackId}/duplicates`),
);
const isCanonicalFeedback = computed(() => props.feedback.id === props.canonicalFeedbackId);

function addNote(): void {
    noteForm.post(workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/notes`), {
        preserveScroll: true,
        onSuccess: () => noteForm.reset('body'),
    });
}

function updateStatus(status: unknown): void {
    if (!isFeedbackStatus(status)) {
        return;
    }

    router.patch(
        workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/status`),
        { status },
        { preserveScroll: true },
    );
}

function saveIssueLink(): void {
    issueLinkForm.patch(
        workspacePath(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/issue-link`),
        {
            preserveScroll: true,
        },
    );
}

function linkDuplicate(): void {
    duplicateForm.post(duplicateGroupUrl.value, {
        preserveScroll: true,
        onSuccess: () => duplicateForm.reset(),
    });
}

function unlinkDuplicate(feedbackId: number): void {
    router.delete(`${duplicateGroupUrl.value}/${feedbackId}`, { preserveScroll: true });
}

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
</script>

<template>
    <AppLayout
        :title="t('feedback.triageTitle')"
        :description="`${props.projectName} · ${t('feedback.privateDetails')}`"
    >
        <div class="flex flex-col gap-6">
            <Button as-child variant="ghost" class="w-fit px-0">
                <Link :href="workspacePath(`/projects/${props.feedback.project_id}`)"
                    >{{ t('feedback.backToProject') }}
                </Link>
            </Button>

            <Card data-tour="feedback-detail">
                <CardHeader class="gap-3 sm:flex-row sm:items-start sm:justify-between">
                    <div class="flex flex-col gap-1">
                        <CardTitle class="break-all">{{ props.feedback.email || t('feedback.anonymous') }} </CardTitle>
                        <CardDescription class="wrap-anywhere">
                            {{ t('feedback.duplicateReport') }} #{{ props.feedback.id }} · {{ props.projectName }}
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
                    <p class="whitespace-pre-wrap break-words leading-6">{{ props.feedback.message }}</p>
                </CardContent>
                <CardFooter class="flex flex-wrap items-center justify-between gap-3">
                    <ToggleGroup
                        type="single"
                        variant="outline"
                        size="sm"
                        :model-value="props.feedback.status"
                        :aria-label="`${t('feedback.statusFor')} ${props.feedback.id}`"
                        @update:model-value="updateStatus"
                    >
                        <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress"
                            >{{ t('status.inProgress') }}
                        </ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }} </ToggleGroupItem>
                    </ToggleGroup>
                </CardFooter>
            </Card>

            <Card v-if="props.reproductionContext">
                <CardHeader>
                    <CardTitle>{{ t('feedback.reproductionContext') }}</CardTitle>
                </CardHeader>
                <CardContent>
                    <dl class="grid gap-4 text-sm sm:grid-cols-2">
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
                </CardContent>
            </Card>

            <Card>
                <CardHeader>
                    <CardTitle>{{ t('feedback.duplicateGroup') }}</CardTitle>
                    <CardDescription>{{ t('feedback.duplicateCount') }}: {{ props.duplicateCount }} </CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-5">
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
                                    :href="
                                        workspacePath(`/projects/${props.feedback.project_id}/feedback/${related.id}`)
                                    "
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
                            <p class="whitespace-pre-wrap break-words text-sm leading-6">{{ related.message }}</p>
                            <Button
                                v-if="isCanonicalFeedback"
                                type="button"
                                variant="ghost"
                                class="w-fit"
                                @click="unlinkDuplicate(related.id)"
                            >
                                {{ t('feedback.unlinkDuplicate') }}
                            </Button>
                        </li>
                    </ol>

                    <form v-if="isCanonicalFeedback" class="flex flex-col gap-4" @submit.prevent="linkDuplicate">
                        <FieldGroup>
                            <Field :data-invalid="duplicateForm.errors.related_feedback_id ? 'true' : undefined">
                                <FieldLabel for="related-feedback-id">{{ t('feedback.duplicateIdLabel') }} </FieldLabel>
                                <Input
                                    id="related-feedback-id"
                                    :aria-label="t('feedback.duplicateIdLabel')"
                                    v-model="duplicateForm.related_feedback_id"
                                    type="number"
                                    min="1"
                                    required
                                    :aria-invalid="Boolean(duplicateForm.errors.related_feedback_id)"
                                    :aria-describedby="
                                        duplicateForm.errors.related_feedback_id
                                            ? 'related-feedback-id-error'
                                            : undefined
                                    "
                                />
                                <FieldError
                                    v-if="duplicateForm.errors.related_feedback_id"
                                    id="related-feedback-id-error"
                                >
                                    {{ duplicateForm.errors.related_feedback_id }}
                                </FieldError>
                            </Field>
                        </FieldGroup>
                        <Button type="submit" variant="outline" :disabled="duplicateForm.processing">
                            {{ t('feedback.linkDuplicate') }}
                        </Button>
                    </form>

                    <p v-else class="text-sm text-muted-foreground">
                        {{ t('feedback.duplicateMember') }}
                        <Link
                            :href="
                                workspacePath(
                                    `/projects/${props.feedback.project_id}/feedback/${props.canonicalFeedbackId}`,
                                )
                            "
                            class="text-primary underline underline-offset-4"
                        >
                            {{ t('feedback.viewCanonical') }} #{{ props.canonicalFeedbackId }}
                        </Link>
                    </p>
                </CardContent>
            </Card>

            <Card v-if="props.canReply || props.replies.length > 0">
                <CardHeader>
                    <CardTitle id="feedback-reply-title">{{ t('feedback.replyTitle') }}</CardTitle>
                    <CardDescription v-if="props.canReply">{{ t('feedback.replyDescription') }} </CardDescription>
                    <CardDescription v-else>{{ t('feedback.replyUnavailable') }}</CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-5">
                    <form
                        v-if="props.canReply"
                        :action="replyUrl"
                        method="post"
                        aria-labelledby="feedback-reply-title"
                        class="flex flex-col gap-4"
                        @submit.prevent="previewReply"
                    >
                        <FieldGroup>
                            <Field :data-invalid="replyBodyError ? 'true' : undefined">
                                <FieldLabel for="feedback-reply-body">{{ t('feedback.replyBody') }}</FieldLabel>
                                <Textarea
                                    id="feedback-reply-body"
                                    :aria-label="t('feedback.replyBody')"
                                    v-model="replyForm.body"
                                    name="body"
                                    required
                                    maxlength="2000"
                                    :placeholder="t('feedback.replyBodyPlaceholder')"
                                    :aria-invalid="Boolean(replyBodyError)"
                                    :aria-describedby="replyBodyError ? 'feedback-reply-body-error' : undefined"
                                    @update:model-value="clearReplyPreview"
                                />
                                <FieldError v-if="replyBodyError" id="feedback-reply-body-error" role="alert">
                                    {{ replyBodyError }}
                                </FieldError>
                            </Field>
                        </FieldGroup>
                        <input type="hidden" name="idempotency_key" :value="replyForm.idempotency_key" />
                        <Button type="submit" variant="outline" :disabled="replyForm.processing">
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
                        <p class="whitespace-pre-wrap break-words leading-6">{{ replyPreview }}</p>
                        <Button type="button" :disabled="replyForm.processing" @click="sendReply">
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
                                <p class="break-all text-sm">{{ t('feedback.replyTo') }}: {{ reply.to_email }}</p>
                                <p class="text-sm font-medium">{{ reply.subject }}</p>
                                <p class="whitespace-pre-wrap break-words leading-6">{{ reply.body }}</p>
                                <p v-if="reply.failure_detail" class="text-sm text-destructive">
                                    {{ reply.failure_detail }}
                                </p>
                            </li>
                        </ol>
                    </section>
                </CardContent>
            </Card>

            <section class="grid gap-6 lg:grid-cols-2">
                <Card>
                    <CardHeader>
                        <CardTitle>{{ t('feedback.addPrivateNote') }}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <form class="flex flex-col gap-4" @submit.prevent="addNote">
                            <FieldGroup>
                                <Field :data-invalid="noteForm.errors.body ? 'true' : undefined">
                                    <FieldLabel for="private-note">{{ t('feedback.noteLabel') }}</FieldLabel>
                                    <Textarea
                                        id="private-note"
                                        :aria-label="t('feedback.noteLabel')"
                                        v-model="noteForm.body"
                                        required
                                        maxlength="2000"
                                        :aria-invalid="Boolean(noteForm.errors.body)"
                                    />
                                    <FieldError v-if="noteForm.errors.body">{{ noteForm.errors.body }}</FieldError>
                                </Field>
                            </FieldGroup>
                            <Button type="submit" :disabled="noteForm.processing">
                                {{ t('feedback.saveNote') }}
                            </Button>
                        </form>
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>{{ t('feedback.issueLink') }}</CardTitle>
                    </CardHeader>
                    <CardContent>
                        <form class="flex flex-col gap-4" @submit.prevent="saveIssueLink">
                            <FieldGroup>
                                <Field :data-invalid="issueLinkForm.errors.external_issue_url ? 'true' : undefined">
                                    <FieldLabel for="issue-link">{{ t('feedback.issueUrlLabel') }}</FieldLabel>
                                    <Input
                                        id="issue-link"
                                        :aria-label="t('feedback.issueUrlLabel')"
                                        v-model="issueLinkForm.external_issue_url"
                                        type="url"
                                        maxlength="512"
                                        :aria-invalid="Boolean(issueLinkForm.errors.external_issue_url)"
                                    />
                                    <FieldError v-if="issueLinkForm.errors.external_issue_url">
                                        {{ issueLinkForm.errors.external_issue_url }}
                                    </FieldError>
                                </Field>
                            </FieldGroup>
                            <Button type="submit" variant="outline" :disabled="issueLinkForm.processing">
                                {{ t('feedback.saveIssueLink') }}
                            </Button>
                            <a
                                v-if="props.feedback.external_issue_url"
                                :href="props.feedback.external_issue_url"
                                target="_blank"
                                rel="noopener noreferrer"
                                class="break-all text-sm text-primary underline underline-offset-4"
                            >
                                {{ props.feedback.external_issue_url }}
                            </a>
                        </form>
                    </CardContent>
                </Card>
            </section>

            <section class="flex flex-col gap-4" aria-labelledby="triage-timeline-title">
                <h2 id="triage-timeline-title" class="text-lg font-medium">{{ t('feedback.timeline') }}</h2>
                <p v-if="timeline.length === 0" class="text-sm text-muted-foreground">
                    {{ t('feedback.timelineEmpty') }}
                </p>
                <Card v-for="item in timeline" :key="`${item.kind}-${item.id}`">
                    <CardHeader class="flex-row items-center justify-between gap-3">
                        <CardTitle class="text-sm">
                            {{ item.kind === 'note' ? t('feedback.privateNote') : t('feedback.statusChanged') }}
                        </CardTitle>
                        <CardDescription>{{ formatDate(item.created_at) }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <p v-if="item.kind === 'note'" class="whitespace-pre-wrap break-words leading-6">
                            {{ item.body }}
                        </p>
                        <p v-else class="text-sm">
                            {{ statusLabel(item.previous_status) }} → {{ statusLabel(item.new_status) }}
                        </p>
                    </CardContent>
                </Card>
            </section>
        </div>
    </AppLayout>
</template>
