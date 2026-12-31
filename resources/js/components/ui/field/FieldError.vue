<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { computed, useSlots } from 'vue';
import { useFieldRegistration } from './context';

const props = defineProps<{
    id?: string;
    class?: HTMLAttributes['class'];
    errors?: Array<string | { message: string | undefined } | undefined>;
}>();

const slots = useSlots();

const content = computed(() => {
    if (!props.errors || props.errors.length === 0) return null;

    const uniqueErrors = [
        ...new Map(
            props.errors
                .map((error) => (typeof error === 'string' ? error : error?.message))
                .filter((message): message is string => Boolean(message))
                .map((message) => [message, message]),
        ).values(),
    ];

    if (uniqueErrors.length === 0) return null;

    if (uniqueErrors.length === 1) {
        return uniqueErrors[0];
    }

    return uniqueErrors;
});

const hasContent = computed(() => Boolean(slots.default || content.value));
const errorId = useFieldRegistration(
    'error',
    () => props.id,
    () => hasContent.value,
);
</script>

<template>
    <div
        v-if="hasContent"
        :id="errorId"
        role="alert"
        data-slot="field-error"
        :class="cn('text-destructive text-sm font-normal', props.class)"
    >
        <slot v-if="$slots.default" />

        <template v-else-if="typeof content === 'string'">
            {{ content }}
        </template>

        <ul v-else-if="Array.isArray(content)" class="ml-4 flex list-disc flex-col gap-1">
            <li v-for="(error, index) in content" :key="index">
                {{ error }}
            </li>
        </ul>
    </div>
</template>
