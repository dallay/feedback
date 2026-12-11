<script setup lang="ts">
import { Link, router, useForm } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import {
    FEEDBACK_STATUS,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackNote,
    type FeedbackStatus,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';

const props = defineProps<{
    projectName: string;
    feedback: FeedbackMessage;
    notes: FeedbackNote[];
}>();

const noteForm = useForm({ body: '' });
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
            </section>
        </div>
    </AppLayout>
</template>
