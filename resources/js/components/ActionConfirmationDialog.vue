<script setup lang="ts">
import { ref } from 'vue';
import {
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogOverlay,
    AlertDialogPortal,
    AlertDialogRoot,
    AlertDialogTitle,
    AlertDialogTrigger,
} from 'reka-ui';
import { Button } from '@/components/ui/button';

const props = defineProps<{
    title: string;
    description: string;
    subject: string;
    cancelLabel: string;
    confirmLabel: string;
}>();

const emit = defineEmits<{
    confirm: [];
}>();

const open = ref(false);
</script>

<template>
    <AlertDialogRoot v-model:open="open">
        <AlertDialogTrigger as-child>
            <slot />
        </AlertDialogTrigger>
        <AlertDialogPortal>
            <AlertDialogOverlay class="fixed inset-0 bg-black/50" />
            <AlertDialogContent
                class="fixed top-1/2 left-1/2 flex max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 flex-col gap-5 overflow-y-auto rounded-xl border bg-background p-5 text-foreground shadow-lg sm:p-6"
            >
                <div class="flex flex-col gap-1">
                    <AlertDialogTitle class="text-lg font-semibold">{{ props.title }}</AlertDialogTitle>
                    <AlertDialogDescription class="text-sm text-muted-foreground">
                        {{ props.description }}
                    </AlertDialogDescription>
                </div>
                <code class="break-all rounded bg-muted p-3 text-sm">{{ props.subject }}</code>
                <div class="flex flex-wrap justify-end gap-2">
                    <AlertDialogCancel as-child>
                        <Button type="button" variant="outline">{{ props.cancelLabel }}</Button>
                    </AlertDialogCancel>
                    <AlertDialogAction as-child>
                        <Button type="button" variant="destructive" @click="emit('confirm')">
                            {{ props.confirmLabel }}
                        </Button>
                    </AlertDialogAction>
                </div>
            </AlertDialogContent>
        </AlertDialogPortal>
    </AlertDialogRoot>
</template>
