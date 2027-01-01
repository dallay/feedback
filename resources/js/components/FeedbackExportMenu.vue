<script setup lang="ts">
import { computed } from 'vue';
import { ChevronDown, Download } from '@lucide/vue';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { t } from '@/i18n';
import { feedbackExportUrl } from '@/lib/feedback-export';
import type { FeedbackCategoryFilter, FeedbackFilter } from '@/types/feedback';
import { useWorkspacePath } from '@/workspaces/paths';

const props = withDefaults(
    defineProps<{
        basePath: string;
        status: FeedbackFilter;
        category: FeedbackCategoryFilter;
        search: string;
        total: number;
        triggerClass?: string;
    }>(),
    {
        triggerClass: '',
    },
);

const workspacePath = useWorkspacePath();

const resolvedPath = computed(() => workspacePath(props.basePath));

const csvHref = computed(() =>
    feedbackExportUrl(resolvedPath.value, 'csv', {
        status: props.status,
        category: props.category,
        search: props.search,
    }),
);

const jsonHref = computed(() =>
    feedbackExportUrl(resolvedPath.value, 'json', {
        status: props.status,
        category: props.category,
        search: props.search,
    }),
);

const matchingSummary = computed(() => {
    if (props.total === 1) {
        return t('export.matchingSingle');
    }
    return `${t('export.matchingPrefix')} ${props.total} ${t('export.matchingSuffix')}`;
});
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button
                type="button"
                variant="outline"
                :disabled="props.total === 0"
                :class="['gap-1.5', props.triggerClass]"
            >
                <Download aria-hidden="true" data-icon="inline-start" class="shrink-0" />
                <span>{{ t('export.button') }}</span>
                <ChevronDown aria-hidden="true" data-icon="inline-end" class="shrink-0 text-muted-foreground" />
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-64">
            <DropdownMenuGroup>
                <DropdownMenuItem as-child>
                    <a :href="csvHref" class="flex cursor-pointer flex-col items-start gap-0.5 px-3 py-2">
                        <span class="font-medium text-foreground">{{ t('export.csv') }}</span>
                        <span class="text-xs text-muted-foreground">{{ t('export.csvDescription') }}</span>
                    </a>
                </DropdownMenuItem>
                <DropdownMenuItem as-child>
                    <a :href="jsonHref" class="flex cursor-pointer flex-col items-start gap-0.5 px-3 py-2">
                        <span class="font-medium text-foreground">{{ t('export.json') }}</span>
                        <span class="text-xs text-muted-foreground">{{ t('export.jsonDescription') }}</span>
                    </a>
                </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <div class="px-3 py-1.5 text-xs text-muted-foreground">
                {{ matchingSummary }}
            </div>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
