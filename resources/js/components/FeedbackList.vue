<script lang="ts" setup>
import { Link, router, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Spinner } from '@/components/ui/spinner';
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
import { createStatusUpdateCallbacks, type StatusUpdateErrorKey } from '@/lib/status-update';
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

const pendingStatusIds = ref<Record<number, boolean>>({});
const statusErrors = ref<Record<number, StatusUpdateErrorKey>>({});
const statusResetKeys = ref<Record<number, number>>({});

const tableColumns = computed(() => [
    { label: t('feedback.table.date'), class: 'hidden xl:table-cell xl:w-32' },
    { label: t('feedback.table.message'), class: 'w-full xl:min-w-60' },
    { label: t('feedback.table.category'), class: 'hidden xl:table-cell xl:w-32' },
    { label: t('feedback.table.status'), class: 'hidden xl:table-cell xl:min-w-48' },
    ...(props.showProject ? [{ label: t('feedback.table.project'), class: 'hidden xl:table-cell xl:w-40' }] : []),
    { label: t('feedback.table.actions'), class: 'hidden xl:table-cell xl:w-32' },
]);

function reportHref(message: FeedbackMessage): string {
    const path = workspacePath(`/projects/${message.project_id}/feedback/${message.id}`);
    return triageHref(path, page.url, props.showProject === true);
}

function projectHref(message: FeedbackMessage): string {
    return workspacePath(`/projects/${message.project_id}`);
}

function projectName(message: FeedbackMessage): string {
    const name = message.project_name?.trim();
    return name || t('feedback.project');
}

function isStatusPending(id: number): boolean {
    return Boolean(pendingStatusIds.value[id]);
}

function statusError(id: number): StatusUpdateErrorKey | undefined {
    return statusErrors.value[id];
}

function setRowPending(id: number, pending: boolean): void {
    const next = { ...pendingStatusIds.value };
    if (pending) {
        next[id] = true;
    } else {
        delete next[id];
    }
    pendingStatusIds.value = next;
}

function setRowError(id: number, errorKey: StatusUpdateErrorKey | null): void {
    const next = { ...statusErrors.value };
    if (errorKey === null) {
        delete next[id];
    } else {
        next[id] = errorKey;
        statusResetKeys.value = {
            ...statusResetKeys.value,
            [id]: (statusResetKeys.value[id] ?? 0) + 1,
        };
    }
    statusErrors.value = next;
}

function updateStatus(id: number, status: unknown): void {
    if (!isFeedbackStatus(status) || isStatusPending(id)) {
        return;
    }

    const message = props.messages.find((item) => item.id === id);

    if (!message || message.status === status) {
        return;
    }

    const callbacks = createStatusUpdateCallbacks({
        setPending: (pending) => setRowPending(id, pending),
        setError: (errorKey) => setRowError(id, errorKey),
    });

    router.patch(
        workspacePath(`/projects/${message.project_id}/feedback/${id}/status`),
        { status },
        {
            preserveScroll: true,
            ...callbacks,
        },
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
                            <div class="flex flex-wrap items-center gap-2">
                                <Badge variant="outline" class="shrink-0 font-mono">#{{ message.id }}</Badge>
                                <p class="break-all text-xs font-medium text-muted-foreground">
                                    {{ message.email || t('feedback.anonymous') }}
                                </p>
                            </div>
                            <p class="line-clamp-3 whitespace-pre-wrap wrap-anywhere leading-6 xl:line-clamp-none">
                                {{ message.message }}
                            </p>
                            <div class="flex flex-wrap items-center gap-x-2 gap-y-1 pt-1 xl:hidden">
                                <Badge variant="outline">{{ categoryLabel(message.category) }}</Badge>
                                <Badge :variant="statusVariant(message.status)">{{
                                    statusLabel(message.status)
                                }}</Badge>
                                <Link
                                    v-if="showProject"
                                    :href="projectHref(message)"
                                    class="inline-flex min-h-11 items-center text-xs font-medium text-primary underline underline-offset-4 hover:text-primary/80"
                                >
                                    {{ projectName(message) }}
                                </Link>
                            </div>
                            <div class="flex flex-col gap-1.5 pt-1 xl:hidden">
                                <ToggleGroup
                                    :key="`compact-status-${message.id}-${statusResetKeys[message.id] ?? 0}`"
                                    :aria-label="`${t('feedback.statusFor')} ${message.id}`"
                                    :disabled="isStatusPending(message.id)"
                                    :model-value="message.status"
                                    size="sm"
                                    type="single"
                                    variant="outline"
                                    @update:model-value="updateStatus(message.id, $event)"
                                >
                                    <ToggleGroupItem
                                        class="min-h-11 px-2.5 text-xs sm:px-3"
                                        :value="FEEDBACK_STATUS.New"
                                        >{{ t('status.new') }}
                                    </ToggleGroupItem>
                                    <ToggleGroupItem
                                        class="min-h-11 px-2.5 text-xs sm:px-3"
                                        :value="FEEDBACK_STATUS.InProgress"
                                        >{{ t('status.inProgress') }}
                                    </ToggleGroupItem>
                                    <ToggleGroupItem
                                        class="min-h-11 px-2.5 text-xs sm:px-3"
                                        :value="FEEDBACK_STATUS.Resolved"
                                        >{{ t('status.resolved') }}
                                    </ToggleGroupItem>
                                </ToggleGroup>
                                <p
                                    v-if="isStatusPending(message.id)"
                                    role="status"
                                    class="inline-flex items-center gap-1.5 text-xs text-muted-foreground"
                                >
                                    <Spinner class="size-3.5" />
                                    <span>{{ t('feedback.statusSaving') }}</span>
                                </p>
                                <p v-else-if="statusError(message.id)" role="alert" class="text-xs text-destructive">
                                    {{ t(statusError(message.id)!) }}
                                </p>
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
                                :key="`desktop-status-${message.id}-${statusResetKeys[message.id] ?? 0}`"
                                :aria-label="`${t('feedback.statusFor')} ${message.id}`"
                                :disabled="isStatusPending(message.id)"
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
                            <p
                                v-if="isStatusPending(message.id)"
                                role="status"
                                class="inline-flex items-center gap-1.5 text-xs text-muted-foreground"
                            >
                                <Spinner class="size-3.5" />
                                <span>{{ t('feedback.statusSaving') }}</span>
                            </p>
                            <p v-else-if="statusError(message.id)" role="alert" class="text-xs text-destructive">
                                {{ t(statusError(message.id)!) }}
                            </p>
                        </div>
                    </TableCell>
                    <TableCell v-if="showProject" class="hidden align-top xl:table-cell">
                        <Link
                            :href="projectHref(message)"
                            class="font-medium text-primary underline underline-offset-4 hover:text-primary/80"
                        >
                            {{ projectName(message) }}
                        </Link>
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
