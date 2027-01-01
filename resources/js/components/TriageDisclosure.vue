<script setup lang="ts">
import { ChevronDown } from '@lucide/vue';
import { Badge } from '@/components/ui/badge';
import { cn } from '@/lib/utils';

defineProps<{
    title: string;
    expanded: boolean;
    description?: string;
    badge?: string;
    highlighted?: boolean;
}>();
</script>

<template>
    <details
        :open="expanded"
        :class="cn('group rounded-xl border bg-card', highlighted && 'border-primary/30 ring-1 ring-primary/10')"
    >
        <summary
            class="flex min-h-11 cursor-pointer list-none items-center gap-2 rounded-xl px-4 py-2 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 [&::-webkit-details-marker]:hidden"
        >
            <span class="min-w-0 flex-1">
                <span class="flex flex-wrap items-center gap-2">
                    <span class="font-medium">{{ title }}</span>
                    <Badge v-if="badge" variant="secondary" class="text-[11px] font-medium">
                        {{ badge }}
                    </Badge>
                </span>
                <span v-if="description" class="block text-xs text-muted-foreground">{{ description }}</span>
            </span>
            <ChevronDown aria-hidden="true" class="size-4 shrink-0 group-open:rotate-180" />
        </summary>
        <div class="min-w-0 px-4 pb-4">
            <slot />
        </div>
    </details>
</template>
