<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Table, TableBody, TableCaption, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import {
    FEEDBACK_STATUS,
    type FeedbackCategory,
    type FeedbackMessage,
    type FeedbackPagination,
    type FeedbackStatus,
} from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';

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

function updateStatus(id: number, status: unknown): void {
    if (!isFeedbackStatus(status)) {
        return;
    }

    const message = props.messages.find((item) => item.id === id);

    if (!message) {
        return;
    }

    router.patch(`/projects/${message.project_id}/feedback/${id}/status`, { status }, { preserveScroll: true });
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
    <section
        v-if="messages.length > 0"
        :aria-label="t('feedback.tableTitle')"
        aria-describedby="feedback-table-scroll-help"
    >
        <p id="feedback-table-scroll-help" class="text-xs text-muted-foreground md:hidden">
            {{ t('feedback.tableScrollHint') }}
        </p>
        <Table class="min-w-[64rem]">
            <TableCaption class="sr-only">{{ t('feedback.tableTitle') }}</TableCaption>
            <TableHeader>
                <TableRow class="hover:bg-transparent">
                    <TableHead scope="col" class="w-36">{{ t('feedback.table.date') }}</TableHead>
                    <TableHead scope="col" class="min-w-80">{{ t('feedback.table.message') }}</TableHead>
                    <TableHead scope="col" class="w-36">{{ t('feedback.table.category') }}</TableHead>
                    <TableHead scope="col" class="w-72">{{ t('feedback.table.status') }}</TableHead>
                    <TableHead v-if="showProject" scope="col" class="w-28">
                        {{ t('feedback.table.project') }}
                    </TableHead>
                    <TableHead scope="col" class="w-36">{{ t('feedback.table.actions') }}</TableHead>
                </TableRow>
            </TableHeader>
            <TableBody>
                <TableRow v-for="message in messages" :key="message.id">
                    <TableCell class="align-top">
                        <time :datetime="message.created_at">{{ formatDate(message.created_at) }}</time>
                    </TableCell>
                    <TableCell class="min-w-80 max-w-xl whitespace-normal">
                        <div class="flex flex-col gap-1">
                            <p class="break-all text-xs font-medium text-muted-foreground">
                                {{ message.email || t('feedback.anonymous') }}
                            </p>
                            <p class="whitespace-pre-wrap break-words leading-6">{{ message.message }}</p>
                        </div>
                    </TableCell>
                    <TableCell class="align-top">
                        <Badge variant="outline">{{ categoryLabel(message.category) }}</Badge>
                    </TableCell>
                    <TableCell class="align-top">
                        <div class="flex flex-col items-start gap-2">
                            <Badge :variant="statusVariant(message.status)">{{ statusLabel(message.status) }}</Badge>
                            <ToggleGroup
                                type="single"
                                variant="outline"
                                size="sm"
                                :model-value="message.status"
                                :aria-label="`${t('feedback.statusFor')} ${message.id}`"
                                @update:model-value="updateStatus(message.id, $event)"
                            >
                                <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress">{{
                                    t('status.inProgress')
                                }}</ToggleGroupItem>
                                <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{
                                    t('status.resolved')
                                }}</ToggleGroupItem>
                            </ToggleGroup>
                        </div>
                    </TableCell>
                    <TableCell v-if="showProject" class="align-top">
                        {{ message.project_id }}
                    </TableCell>
                    <TableCell class="align-top">
                        <Button as-child variant="ghost" size="sm">
                            <Link
                                :href="`/projects/${message.project_id}/feedback/${message.id}`"
                                :aria-label="`${t('feedback.openTriage')}: ${message.id}`"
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
        class="flex flex-wrap items-center justify-between gap-3"
        :aria-label="t('feedback.pagination')"
    >
        <p class="text-sm text-muted-foreground">
            {{ t('feedback.page') }} {{ pagination.currentPage }} {{ t('feedback.of') }} {{ pagination.lastPage }}
        </p>
        <div class="flex items-center gap-2">
            <Button v-if="pagination.previousUrl" as-child variant="outline" size="sm">
                <Link :href="pagination.previousUrl">{{ t('feedback.previousPage') }}</Link>
            </Button>
            <Button v-else variant="outline" size="sm" disabled>{{ t('feedback.previousPage') }}</Button>
            <Button v-if="pagination.nextUrl" as-child variant="outline" size="sm">
                <Link :href="pagination.nextUrl">{{ t('feedback.nextPage') }}</Link>
            </Button>
            <Button v-else variant="outline" size="sm" disabled>{{ t('feedback.nextPage') }}</Button>
        </div>
    </nav>
</template>
