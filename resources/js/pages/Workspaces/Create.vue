<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { nextTick } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { t } from '@/i18n';

const form = useForm({ name: '', slug: '' });

function submit(): void {
    form.post('/workspaces', {
        onError: (errors) => {
            void nextTick(() => document.getElementById(errors.name ? 'workspace-name' : 'workspace-slug')?.focus());
        },
    });
}
</script>

<template>
    <AppLayout :title="t('workspaces.create')" :description="t('workspaces.createDescription')">
        <form class="grid max-w-xl gap-5 rounded-lg border bg-card p-5" @submit.prevent="submit">
            <FieldGroup>
                <Field>
                    <label class="text-sm font-medium" for="workspace-name">{{ t('workspaces.name') }}</label>
                    <Input
                        id="workspace-name"
                        :model-value="form.name"
                        :aria-invalid="Boolean(form.errors.name)"
                        :aria-describedby="form.errors.name ? 'workspace-name-error' : undefined"
                        maxlength="120"
                        required
                        @update:model-value="form.name = String($event)"
                    />
                    <FieldError v-if="form.errors.name" id="workspace-name-error">{{
                        t('workspaces.workspaceNameError')
                    }}</FieldError>
                </Field>
                <Field>
                    <label class="text-sm font-medium" for="workspace-slug">{{ t('workspaces.slug') }}</label>
                    <Input
                        id="workspace-slug"
                        :model-value="form.slug"
                        :aria-invalid="Boolean(form.errors.slug)"
                        :aria-describedby="
                            form.errors.slug ? 'workspace-slug-help workspace-slug-error' : 'workspace-slug-help'
                        "
                        maxlength="80"
                        autocapitalize="none"
                        :spellcheck="false"
                        required
                        @update:model-value="form.slug = String($event)"
                    />
                    <span id="workspace-slug-help" class="text-sm text-muted-foreground">{{
                        t('workspaces.slugHelp')
                    }}</span>
                    <FieldError v-if="form.errors.slug" id="workspace-slug-error">{{
                        t('workspaces.workspaceSlugError')
                    }}</FieldError>
                </Field>
            </FieldGroup>
            <div class="flex flex-wrap gap-3">
                <Button type="submit" :disabled="form.processing">{{ t('workspaces.create') }}</Button>
                <Button as-child variant="outline"><Link href="/workspaces">{{ t('workspaces.title') }}</Link></Button>
            </div>
        </form>
    </AppLayout>
</template>
