<script setup lang="ts">
import { ChevronDown } from '@lucide/vue';

defineProps<{
    title: string;
    expanded: boolean;
    description?: string;
}>();
</script>

<template>
    <details :open="expanded" class="group rounded-xl border bg-card">
        <summary
            class="flex min-h-11 cursor-pointer list-none items-center gap-2 rounded-xl px-4 py-2 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 [&::-webkit-details-marker]:hidden"
        >
            <span class="min-w-0 flex-1">
                <span class="block font-medium">{{ title }}</span>
                <span v-if="description" class="block text-xs text-muted-foreground">{{ description }}</span>
            </span>
            <ChevronDown aria-hidden="true" class="size-4 shrink-0 group-open:rotate-180" />
        </summary>
        <div class="min-w-0 px-4 pb-4">
            <slot />
        </div>
    </details>
</template>
