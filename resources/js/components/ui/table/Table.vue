<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

type TableColumn = {
    label: string;
    class?: HTMLAttributes['class'];
};

const props = defineProps<{
    class?: HTMLAttributes['class'];
    caption: string;
    columns: TableColumn[];
}>();
</script>

<template>
    <div data-slot="table-container" class="relative w-full overflow-x-auto">
        <table data-slot="table" :class="cn('w-full caption-bottom text-sm', props.class)">
            <caption data-slot="table-caption" class="text-muted-foreground mt-4 text-sm sr-only">
                {{ props.caption }}
            </caption>
            <thead data-slot="table-header" class="[&_tr]:border-b">
                <tr
                    data-slot="table-row"
                    class="hover:bg-transparent data-[state=selected]:bg-muted border-b transition-colors has-aria-expanded:bg-muted/50"
                >
                    <th
                        v-for="column in props.columns"
                        :key="column.label"
                        scope="col"
                        data-slot="table-head"
                        :class="
                            cn(
                                'text-foreground h-10 px-2 text-left align-middle font-medium whitespace-nowrap [&:has([role=checkbox])]:pr-0',
                                column.class,
                            )
                        "
                    >
                        {{ column.label }}
                    </th>
                </tr>
            </thead>
            <slot />
        </table>
    </div>
</template>
