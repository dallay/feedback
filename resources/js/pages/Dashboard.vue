<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { ref } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import FeedbackList from '@/components/FeedbackList.vue';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { FEEDBACK_STATUS, type FeedbackFilter, type FeedbackMessage } from '@/types/feedback';
import { t } from '@/i18n';

const props = defineProps<{
    ownerName: string;
    messages: FeedbackMessage[];
    selectedStatus: FeedbackFilter;
}>();

const selectedStatus = ref<FeedbackFilter>(props.selectedStatus);

function filterMessages(value: unknown): void {
    if (!isFeedbackFilter(value) || value === selectedStatus.value) {
        return;
    }

    selectedStatus.value = value;
    router.get('/dashboard', { status: value }, { preserveState: true, preserveScroll: true, replace: true });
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
    <AppLayout :title="t('nav.inbox')" :description="`${t('dashboard.greeting')} ${props.ownerName}. ${t('dashboard.description')}`">
        <section class="flex flex-col gap-4">
            <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                <h2 class="text-lg font-medium">{{ t('dashboard.messages') }}</h2>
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
                    <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress">{{ t('status.inProgress') }}</ToggleGroupItem>
                    <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{ t('status.resolved') }}</ToggleGroupItem>
                </ToggleGroup>
            </div>
            <FeedbackList :messages="props.messages" show-project />
        </section>
    </AppLayout>
</template>