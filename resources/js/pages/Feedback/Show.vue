<script setup lang="ts">
import { computed } from 'vue';
import { Link, router, useForm } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import {
    FEEDBACK_STATUS,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackNote,
    type FeedbackStatus,
    type FeedbackStatusEvent,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';

const props = defineProps<{
    projectName: string;
    feedback: FeedbackMessage;
    notes: FeedbackNote[];
    statusEvents: FeedbackStatusEvent[];
}>();

const noteForm = useForm({ body: '' });
const issueLinkForm = useForm({ external_issue_url: props.feedback.external_issue_url ?? '' });
const statusKeys: Record<FeedbackStatus, TranslationKey> = {
    [FEEDBACK_STATUS.New]: 'status.new',
    [FEEDBACK_STATUS.InProgress]: 'status.inProgress',
    [FEEDBACK_STATUS.Resolved]: 'status.resolved',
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
function addNote(): void {
    noteForm.post(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/notes`, {
        preserveScroll: true,
        onSuccess: () => noteForm.reset('body'),
    });
}

function updateStatus(status: unknown): void {
    if (!isFeedbackStatus(status)) {
        return;
    }

    router.patch(
        `/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/status`,
        { status },
        { preserveScroll: true },
    );
}

function saveIssueLink(): void {
    issueLinkForm.patch(`/projects/${props.feedback.project_id}/feedback/${props.feedback.id}/issue-link`, {
        preserveScroll: true,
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
                <Link :href="`/projects/${props.feedback.project_id}`">{{ t('feedback.backToProject') }}</Link>
            </Button>

            <Card>
                <CardHeader class="gap-3 sm:flex-row sm:items-start sm:justify-between">
                    <div class="flex flex-col gap-1">
                        <CardTitle>{{ props.feedback.email || t('feedback.anonymous') }}</CardTitle>
                        <CardDescription>
                            {{ props.projectName }} · {{ formatDate(props.feedback.created_at) }}
                        </CardDescription>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                        <Badge variant="outline">{{ categoryLabel(props.feedback.category) }}</Badge>
                        <Badge :variant="statusVariant(props.feedback.status)">{{
                            statusLabel(props.feedback.status)
                        }}</Badge>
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
                        <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress">{{
                            t('status.inProgress')
                        }}</ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }}</ToggleGroupItem>
                    </ToggleGroup>
                </CardFooter>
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
