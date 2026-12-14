<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import DashboardOverview from '@/components/DashboardOverview.vue';
import type { DashboardMetrics, MetricsDays } from '@/types/dashboard-metrics';
import FeedbackList from '@/components/FeedbackList.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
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

function changeRange(days: MetricsDays): void {
    if (days !== props.metrics.days) {
        visitDashboard(days);
    }
}

function searchMessages(): void {
    visitDashboard(props.metrics.days);
}

function visitDashboard(days: MetricsDays): void {
    router.get(
        workspacePath('/dashboard'),
        {
            days,
            status: selectedStatus.value,
            category: selectedCategory.value,
            search: search.value.trim() || undefined,
        },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function filterMessages(value: unknown): void {
    if (!isFeedbackFilter(value) || value === selectedStatus.value) {
        return;
    }

    selectedStatus.value = value;
    visitDashboard(props.metrics.days);
}

function filterCategory(value: unknown): void {
    if (!isFeedbackCategoryFilter(value) || value === selectedCategory.value) {
        return;
    }

    selectedCategory.value = value;
    visitDashboard(props.metrics.days);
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
        <DashboardOverview :metrics="props.metrics" @range-change="changeRange" />
        <section id="dashboard-messages" tabindex="-1" data-tour="dashboard-inbox" class="flex flex-col gap-4">
            <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                <h2 class="text-lg font-medium">{{ t('dashboard.messages') }}</h2>
                <div class="flex flex-col gap-2 sm:flex-row sm:items-center">
                    <ToggleGroup
                        type="single"
                        variant="outline"
                        size="sm"
                        :model-value="selectedStatus"
                        :aria-label="t('dashboard.filterStatus')"
                        @update:model-value="filterMessages"
                    >
                        <ToggleGroupItem value="all">{{ t('status.all') }}</ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress"
                            >{{ t('status.inProgress') }}
                        </ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }} </ToggleGroupItem>
                    </ToggleGroup>
                    <Select :model-value="selectedCategory" @update:model-value="filterCategory">
                        <SelectTrigger class="w-full sm:w-48" :aria-label="t('dashboard.filterCategory')">
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            <SelectGroup>
                                <SelectItem value="all">{{ t('category.all') }}</SelectItem>
                                <SelectItem
                                    v-for="category in FEEDBACK_CATEGORY_VALUES"
                                    :key="category"
                                    :value="category"
                                >
                                    {{ t(`category.${category}`) }}
                                </SelectItem>
                                <SelectItem value="uncategorized">{{ t('category.uncategorized') }}</SelectItem>
                            </SelectGroup>
                        </SelectContent>
                    </Select>
                </div>
                <form class="flex w-full gap-2 sm:max-w-sm" @submit.prevent="searchMessages">
                    <Input
                        v-model="search"
                        type="search"
                        maxlength="200"
                        :aria-label="t('dashboard.searchLabel')"
                        :placeholder="t('dashboard.searchPlaceholder')"
                    />
                    <Button type="submit" variant="outline">{{ t('dashboard.search') }}</Button>
                </form>
            </div>
            <FeedbackList :messages="props.messages" :pagination="props.pagination" show-project />
        </section>
    </AppLayout>
</template>
