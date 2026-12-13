<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{
    class?: HTMLAttributes['class'];
}>();
</script>

<template>
    <div data-slot="table-container" class="relative w-full overflow-x-auto">
        <!-- TableHead children render the column headers; the analyzer cannot inspect consumer slots. -->
        <!-- prettier-ignore -->
        <table data-slot="table" :class="cn('w-full caption-bottom text-sm', props.class)"><!-- NOSONAR -->
            <slot />
        </table>
    </div>
</template>
