<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Plus } from '@lucide/vue';
import { nextTick, ref } from 'vue';
import {
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogOverlay,
    DialogPortal,
    DialogRoot,
    DialogTitle,
    DialogTrigger,
} from 'reka-ui';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { t, translateFieldError } from '@/i18n';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const open = ref(false);
const form = useForm({ name: '', origin: '' });

function updateName(value: string | number): void {
    form.name = String(value);
}

function updateOrigin(value: string | number): void {
    form.origin = String(value);
}

function createProject(): void {
    form.post(workspacePath('/projects'), {
        preserveScroll: true,
        onSuccess: () => {
            form.reset();
            open.value = false;
        },
        onError: (errors) => {
            void nextTick(() => {
                document.getElementById(errors.name ? 'project-name' : 'project-origin')?.focus();
            });
        },
    });
}
</script>

<template>
    <DialogRoot v-model:open="open">
        <DialogTrigger as-child>
            <Button class="min-h-11">
                <Plus aria-hidden="true" />
                {{ t('projects.new') }}
            </Button>
        </DialogTrigger>
        <DialogPortal>
            <DialogOverlay class="fixed inset-0 z-50 bg-black/50" />
            <DialogContent
                class="fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 flex-col gap-5 overflow-y-auto rounded-xl border bg-background p-5 text-foreground shadow-lg sm:p-6"
            >
                <div class="flex flex-col gap-1">
                    <DialogTitle class="text-lg font-semibold">{{ t('projects.createTitle') }}</DialogTitle>
                    <DialogDescription class="text-sm text-muted-foreground">{{
                        t('projects.createDescription')
                    }}</DialogDescription>
                </div>
                <form class="flex flex-col gap-5" @submit.prevent="createProject">
                    <FieldGroup>
                        <Field :data-invalid="form.errors.name ? 'true' : undefined">
                            <label
                                for="project-name"
                                class="flex w-fit items-center gap-2 leading-snug text-sm font-medium select-none"
                            >
                                {{ t('projects.nameLabel') }}
                            </label>
                            <Input
                                id="project-name"
                                name="name"
                                required
                                maxlength="120"
                                :placeholder="t('projects.namePlaceholder')"
                                :model-value="form.name"
                                :aria-invalid="Boolean(form.errors.name)"
                                :aria-describedby="form.errors.name ? 'project-name-error' : undefined"
                                @update:model-value="updateName"
                            />
                            <FieldError v-if="form.errors.name" id="project-name-error"
                                >{{ translateFieldError('projectName') }}
                            </FieldError>
                        </Field>
                        <Field :data-invalid="form.errors.origin ? 'true' : undefined">
                            <label
                                for="project-origin"
                                class="flex w-fit items-center gap-2 leading-snug text-sm font-medium select-none"
                            >
                                {{ t('projects.originLabel') }}
                            </label>
                            <Input
                                id="project-origin"
                                name="origin"
                                type="url"
                                inputmode="url"
                                autocomplete="url"
                                autocapitalize="none"
                                autocorrect="off"
                                spellcheck="false"
                                required
                                maxlength="512"
                                :placeholder="t('projects.originPlaceholder')"
                                :model-value="form.origin"
                                :aria-invalid="Boolean(form.errors.origin)"
                                :aria-describedby="
                                    form.errors.origin
                                        ? 'project-origin-help project-origin-error'
                                        : 'project-origin-help'
                                "
                                @update:model-value="updateOrigin"
                            />
                            <p id="project-origin-help" class="text-sm text-muted-foreground">
                                {{ t('projects.originHelp') }}
                            </p>
                            <FieldError v-if="form.errors.origin" id="project-origin-error">
                                {{ translateFieldError('origin') }}
                            </FieldError>
                        </Field>
                    </FieldGroup>
                    <div class="flex flex-wrap justify-end gap-2">
                        <DialogClose as-child>
                            <Button type="button" variant="outline" class="min-h-11">{{ t('projects.cancel') }}</Button>
                        </DialogClose>
                        <Button type="submit" class="min-h-11" :disabled="form.processing">
                            {{ form.processing ? t('projects.creating') : t('projects.createAction') }}
                        </Button>
                    </div>
                </form>
            </DialogContent>
        </DialogPortal>
    </DialogRoot>
</template>
