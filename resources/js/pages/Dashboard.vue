<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { ChevronDown } from '@lucide/vue';
import AppLayout from '@/layouts/AppLayout.vue';
import DashboardOverview from '@/components/DashboardOverview.vue';
import type { DashboardMetrics, MetricsDays } from '@/types/dashboard-metrics';
import FeedbackExportMenu from '@/components/FeedbackExportMenu.vue';
import FeedbackList from '@/components/FeedbackList.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import {
    FEEDBACK_CATEGORY_VALUES,
    FEEDBACK_STATUS,
    type FeedbackCategoryFilter,
    type FeedbackFilter,
    type FeedbackMessage,
    type FeedbackPagination,
} from '@/types/feedback';
import { t } from '@/i18n';
import { isFeedbackCategoryFilter } from '@/widget/category';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const props = defineProps<{
    ownerName: string;
    messages: FeedbackMessage[];
    metrics: DashboardMetrics;
    pagination: FeedbackPagination;
    selectedStatus: FeedbackFilter;
    selectedCategory: FeedbackCategoryFilter;
    selectedSearch: string;
}>();

const selectedStatus = ref<FeedbackFilter>(props.selectedStatus);
const selectedCategory = ref<FeedbackCategoryFilter>(props.selectedCategory);
const search = ref(props.selectedSearch);

const INBOX_FILTER_PROPS = ['messages', 'pagination', 'selectedStatus', 'selectedCategory', 'selectedSearch'];

function changeRange(days: MetricsDays): void {
    if (days !== props.metrics.days) {
        visitDashboard(days);
    }
}

function searchMessages(): void {
    visitDashboard(props.metrics.days, INBOX_FILTER_PROPS);
}

function visitDashboard(days: MetricsDays, only?: string[]): void {
    router.get(
        workspacePath('/dashboard'),
        {
            days,
            status: selectedStatus.value,
            category: selectedCategory.value,
            search: search.value.trim() || undefined,
        },
        { preserveState: true, preserveScroll: true, replace: true, ...(only ? { only } : {}) },
    );
}

function filterMessages(value: unknown): void {
    if (!isFeedbackFilter(value) || value === selectedStatus.value) {
        return;
    }

    selectedStatus.value = value;
    visitDashboard(props.metrics.days, INBOX_FILTER_PROPS);
}

function filterCategory(value: unknown): void {
    if (!isFeedbackCategoryFilter(value) || value === selectedCategory.value) {
        return;
    }

    selectedCategory.value = value;
    visitDashboard(props.metrics.days, INBOX_FILTER_PROPS);
}

function isFeedbackFilter(value: unknown): value is FeedbackFilter {
    return (
        value === 'all' ||
        value === FEEDBACK_STATUS.New ||
        value === FEEDBACK_STATUS.InProgress ||
        value === FEEDBACK_STATUS.Resolved
    );
}
</script>

<template>
    <AppLayout
        :title="t('nav.inbox')"
        :description="`${t('dashboard.greeting')} ${props.ownerName}. ${t('dashboard.description')}`"
    >
        <section id="dashboard-messages" tabindex="-1" data-tour="dashboard-inbox" class="flex min-w-0 flex-col gap-3">
            <div class="flex items-center justify-between gap-2">
                <h2 class="text-lg font-medium">{{ t('dashboard.messages') }}</h2>
                <div class="xl:hidden">
                    <FeedbackExportMenu
                        base-path="/dashboard/export"
                        :status="props.selectedStatus"
                        :category="props.selectedCategory"
                        :search="props.selectedSearch"
                        :total="props.pagination.total"
                        trigger-class="h-9"
                    />
                </div>
            </div>
            <div class="grid gap-2 xl:grid-cols-[minmax(14rem,1fr)_auto] xl:items-center">
                <form role="search" class="flex min-w-0 gap-2" @submit.prevent="searchMessages">
                    <Input
                        v-model="search"
                        type="search"
                        maxlength="200"
                        class="h-11 min-w-0"
                        :aria-label="t('dashboard.searchLabel')"
                        :placeholder="t('dashboard.searchPlaceholder')"
                    />
                    <Button type="submit" variant="outline" class="min-h-11">{{ t('dashboard.search') }}</Button>
                </form>
                <div class="grid grid-cols-2 gap-2 xl:flex xl:items-center">
                    <label class="sr-only" for="dashboard-status">{{ t('dashboard.filterStatus') }}</label>
                    <select
                        id="dashboard-status"
                        :value="selectedStatus"
                        class="border-input focus-visible:ring-ring h-11 w-full min-w-0 rounded-md border bg-background px-3 text-sm focus-visible:ring-2 xl:w-36"
                        @change="filterMessages(($event.target as HTMLSelectElement).value)"
                    >
                        <option value="all">{{ t('status.all') }}</option>
                        <option :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</option>
                        <option :value="FEEDBACK_STATUS.InProgress">{{ t('status.inProgress') }}</option>
                        <option :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }}</option>
                    </select>
                    <label class="sr-only" for="dashboard-category">{{ t('dashboard.filterCategory') }}</label>
                    <select
                        id="dashboard-category"
                        :value="selectedCategory"
                        class="border-input focus-visible:ring-ring h-11 w-full min-w-0 rounded-md border bg-background px-3 text-sm focus-visible:ring-2 xl:w-48"
                        @change="filterCategory(($event.target as HTMLSelectElement).value)"
                    >
                        <option value="all">{{ t('category.all') }}</option>
                        <option v-for="category in FEEDBACK_CATEGORY_VALUES" :key="category" :value="category">
                            {{ t(`category.${category}`) }}
                        </option>
                        <option value="uncategorized">{{ t('category.uncategorized') }}</option>
                    </select>
                    <div class="hidden xl:block">
                        <FeedbackExportMenu
                            base-path="/dashboard/export"
                            :status="props.selectedStatus"
                            :category="props.selectedCategory"
                            :search="props.selectedSearch"
                            :total="props.pagination.total"
                            trigger-class="min-h-11"
                        />
                    </div>
                </div>
            </div>
            <details class="group rounded-xl border bg-card">
                <summary
                    class="flex min-h-11 cursor-pointer list-none items-center gap-2 rounded-xl px-3 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 [&::-webkit-details-marker]:hidden"
                >
                    <span class="font-medium">{{ t('metrics.activityDisclosure') }}</span>
                    <span class="ml-auto text-right text-xs text-muted-foreground"
                        >{{ t('metrics.received') }}: {{ props.metrics.received }}</span
                    >
                    <ChevronDown aria-hidden="true" class="size-4 shrink-0 group-open:rotate-180" />
                </summary>
                <div class="border-t p-3 sm:p-4">
                    <DashboardOverview :metrics="props.metrics" @range-change="changeRange" />
                </div>
            </details>
            <FeedbackList :messages="props.messages" :pagination="props.pagination" show-project />
        </section>
    </AppLayout>
</template>
