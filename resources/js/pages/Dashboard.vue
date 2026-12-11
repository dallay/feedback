<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import FeedbackList from '@/components/FeedbackList.vue';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import {
    FEEDBACK_CATEGORY_VALUES,
    FEEDBACK_STATUS,
    type FeedbackCategoryFilter,
    type FeedbackFilter,
    type FeedbackMessage,
} from '@/types/feedback';
import { t } from '@/i18n';
import { isFeedbackCategoryFilter } from '@/widget/category';

const props = defineProps<{
    ownerName: string;
    messages: FeedbackMessage[];
    selectedStatus: FeedbackFilter;
    selectedCategory: FeedbackCategoryFilter;
}>();

const selectedStatus = ref<FeedbackFilter>(props.selectedStatus);
const selectedCategory = ref<FeedbackCategoryFilter>(props.selectedCategory);

function filterMessages(value: unknown): void {
    if (!isFeedbackFilter(value) || value === selectedStatus.value) {
        return;
    }

    selectedStatus.value = value;
    router.get(
        '/dashboard',
        { status: value, category: selectedCategory.value },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function filterCategory(value: unknown): void {
    if (!isFeedbackCategoryFilter(value) || value === selectedCategory.value) {
        return;
    }

    selectedCategory.value = value;
    router.get(
        '/dashboard',
        { status: selectedStatus.value, category: value },
        { preserveState: true, preserveScroll: true, replace: true },
    );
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
        <section class="flex flex-col gap-4">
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
                        <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress">{{
                            t('status.inProgress')
                        }}</ToggleGroupItem>
                        <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }}</ToggleGroupItem>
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
            </div>
            <FeedbackList :messages="props.messages" show-project />
        </section>
    </AppLayout>
</template>
