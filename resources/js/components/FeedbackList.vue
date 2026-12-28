<script lang="ts" setup>
import { Link, router, usePage } from '@inertiajs/vue3';
import { computed } from 'vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCell, TableRow } from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import {
    FEEDBACK_STATUS,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackPagination,
    type FeedbackStatus,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';
import { triageHref } from '@/lib/triage-navigation';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();
const page = usePage();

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

const props = defineProps<{
    messages: FeedbackMessage[];
    pagination: FeedbackPagination;
    showProject?: boolean;
}>();

const tableColumns = computed(() => [
    { label: t('feedback.table.date'), class: 'hidden xl:table-cell xl:w-32' },
    { label: t('feedback.table.message'), class: 'w-full xl:min-w-60' },
    { label: t('feedback.table.category'), class: 'hidden xl:table-cell xl:w-32' },
    { label: t('feedback.table.status'), class: 'hidden xl:table-cell xl:min-w-48' },
    ...(props.showProject ? [{ label: t('feedback.table.project'), class: 'hidden xl:table-cell xl:w-24' }] : []),
    { label: t('feedback.table.actions'), class: 'hidden xl:table-cell xl:w-32' },
]);

function reportHref(message: FeedbackMessage): string {
    const path = workspacePath(`/projects/${message.project_id}/feedback/${message.id}`);
    return triageHref(path, page.url, props.showProject === true);
}

function updateStatus(id: number, status: unknown): void {
    if (!isFeedbackStatus(status)) {
        return;
    }

    const message = props.messages.find((item) => item.id === id);

    if (!message) {
        return;
    }

    router.patch(
        workspacePath(`/projects/${message.project_id}/feedback/${id}/status`),
        { status },
        { preserveScroll: true },
    );
}

function isFeedbackStatus(status: unknown): status is FeedbackStatus {
    return (
        status === FEEDBACK_STATUS.New || status === FEEDBACK_STATUS.InProgress || status === FEEDBACK_STATUS.Resolved
    );
}

function statusVariant(status: FeedbackStatus): BadgeVariants['variant'] {
    if (status === FEEDBACK_STATUS.Resolved) {
        return 'secondary';
    }

    return status === FEEDBACK_STATUS.InProgress ? 'outline' : 'default';
}

function statusLabel(status: FeedbackStatus): string {
    return t(statusKeys[status]);
}

function categoryLabel(category: FeedbackCategory | null): string {
    return t(category === null ? 'category.uncategorized' : categoryKeys[category]);
}
</script>

<template>
    <Empty v-if="messages.length === 0" class="bg-card">
        <EmptyHeader>
            <EmptyTitle>{{ t('feedback.emptyTitle') }}</EmptyTitle>
            <EmptyDescription>{{ t('feedback.emptyDescription') }}</EmptyDescription>
        </EmptyHeader>
    </Empty>
    <section v-if="messages.length > 0" :aria-label="t('feedback.tableTitle')" data-tour="project-feedback">
        <Table :caption="t('feedback.tableTitle')" :columns="tableColumns" class="table-fixed xl:table-auto">
            <TableBody>
                <TableRow v-for="message in messages" :key="message.id">
                    <TableCell class="hidden align-top xl:table-cell">
                        <time :datetime="message.created_at">{{ formatDate(message.created_at) }}</time>
                    </TableCell>
                    <TableCell class="min-w-0 whitespace-normal xl:min-w-60 xl:max-w-xl">
                        <div class="flex flex-col gap-1">
                            <div class="flex flex-wrap items-center gap-1.5">
                                <Badge variant="outline" class="shrink-0 font-mono">#{{ message.id }}</Badge>
                                <p class="break-all text-xs font-medium text-muted-foreground">
                                    {{ message.email || t('feedback.anonymous') }}
                                </p>
                            </div>
                            <p class="line-clamp-3 whitespace-pre-wrap wrap-anywhere leading-6 xl:line-clamp-none">
                                {{ message.message }}
                            </p>
                            <div class="flex flex-wrap items-center gap-1.5 pt-1 xl:hidden">
                                <Badge variant="outline">{{ categoryLabel(message.category) }}</Badge>
                                <Badge :variant="statusVariant(message.status)">{{
                                    statusLabel(message.status)
                                }}</Badge>
                                <span v-if="showProject" class="text-xs text-muted-foreground"
                                    >{{ t('feedback.project') }} #{{ message.project_id }}</span
                                >
                            </div>
                            <div class="flex flex-wrap items-center justify-between gap-x-2 gap-y-1 xl:hidden">
                                <time :datetime="message.created_at" class="text-xs text-muted-foreground">{{
                                    formatDate(message.created_at)
                                }}</time>
                                <Button as-child size="sm" variant="outline" class="min-h-11">
                                    <Link
                                        :aria-label="`${t('feedback.openTriage')}: ${message.id}`"
                                        :href="reportHref(message)"
                                        >{{ t('feedback.openTriage') }}</Link
                                    >
                                </Button>
                            </div>
                        </div>
                    </TableCell>
                    <TableCell class="hidden align-top xl:table-cell">
                        <Badge variant="outline">{{ categoryLabel(message.category) }}</Badge>
                    </TableCell>
                    <TableCell class="hidden align-top xl:table-cell">
                        <div class="flex flex-col items-start gap-2">
                            <Badge :variant="statusVariant(message.status)">{{ statusLabel(message.status) }} </Badge>
                            <ToggleGroup
                                :aria-label="`${t('feedback.statusFor')} ${message.id}`"
                                :model-value="message.status"
                                size="sm"
                                type="single"
                                variant="outline"
                                @update:model-value="updateStatus(message.id, $event)"
                            >
                                <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }} </ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress"
                                    >{{ t('status.inProgress') }}
                                </ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved"
                                    >{{ t('status.resolved') }}
                                </ToggleGroupItem>
                            </ToggleGroup>
                        </div>
                    </TableCell>
                    <TableCell v-if="showProject" class="hidden align-top xl:table-cell">
                        {{ message.project_id }}
                    </TableCell>
                    <TableCell class="hidden align-top xl:table-cell">
                        <Button as-child size="sm" variant="ghost">
                            <Link
                                :aria-label="`${t('feedback.openTriage')}: ${message.id}`"
                                :href="reportHref(message)"
                            >
                                {{ t('feedback.openTriage') }}
                            </Link>
                        </Button>
                    </TableCell>
                </TableRow>
            </TableBody>
        </Table>
    </section>
    <nav
        v-if="pagination.lastPage > 1"
        :aria-label="t('feedback.pagination')"
        class="flex flex-wrap items-center justify-between gap-3"
    >
        <p class="text-sm text-muted-foreground">
            {{ t('feedback.page') }} {{ pagination.currentPage }} {{ t('feedback.of') }}
            {{ pagination.lastPage }}
        </p>
        <div class="flex items-center gap-2">
            <Button v-if="pagination.previousUrl" as-child size="sm" variant="outline">
                <Link :href="pagination.previousUrl">{{ t('feedback.previousPage') }}</Link>
            </Button>
            <Button v-else disabled size="sm" variant="outline">{{ t('feedback.previousPage') }}</Button>
            <Button v-if="pagination.nextUrl" as-child size="sm" variant="outline">
                <Link :href="pagination.nextUrl">{{ t('feedback.nextPage') }}</Link>
            </Button>
            <Button v-else disabled size="sm" variant="outline">{{ t('feedback.nextPage') }}</Button>
        </div>
    </nav>
</template>
