<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { nextTick } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldGroup } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { Project } from '@/types/feedback';
import { t, translateFieldError } from '@/i18n';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const props = defineProps<{ projects: Project[] }>();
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
        onSuccess: () => form.reset(),
        onError: (errors) => {
            void nextTick(() => {
                document.getElementById(errors.name ? 'project-name' : 'project-origin')?.focus();
            });
        },
    });
}
</script>

<template>
    <AppLayout :title="t('projects.title')" :description="t('projects.description')">
        <section
            id="create-project"
            data-tour="projects-list"
            class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(18rem,0.8fr)]"
        >
            <Card>
                <CardHeader>
                    <CardTitle>{{ t('projects.createTitle') }}</CardTitle>
                    <CardDescription>{{ t('projects.createDescription') }}</CardDescription>
                </CardHeader>
                <CardContent>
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
                                    @update:model-value="updateName"
                                />
                                <FieldError v-if="form.errors.name"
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
                        <Button type="submit" :disabled="form.processing">
                            {{ form.processing ? t('projects.creating') : t('projects.createAction') }}
                        </Button>
                    </form>
                </CardContent>
            </Card>
            <Empty v-if="props.projects.length === 0" class="bg-card">
                <EmptyHeader>
                    <EmptyTitle>{{ t('projects.emptyTitle') }}</EmptyTitle>
                    <EmptyDescription>{{ t('projects.emptyDescription') }}</EmptyDescription>
                </EmptyHeader>
                <EmptyContent>
                    <Button as-child variant="outline">
                        <a href="#create-project">{{ t('projects.createFirst') }}</a>
                    </Button>
                </EmptyContent>
            </Empty>
            <div v-else class="flex flex-col gap-4">
                <Card v-for="project in props.projects" :key="project.id">
                    <CardHeader>
                        <CardTitle class="wrap-anywhere">{{ project.name }}</CardTitle>
                        <CardDescription>{{ t('feedback.project') }} {{ project.id }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <p class="text-sm text-muted-foreground">{{ t('projects.manageDescription') }}</p>
                    </CardContent>
                    <CardFooter>
                        <Button as-child variant="outline">
                            <Link
                                :href="workspacePath(`/projects/${project.id}`)"
                                :aria-label="`${t('projects.open')}: ${project.name}`"
                            >
                                {{ t('projects.open') }}
                            </Link>
                        </Button>
                    </CardFooter>
                </Card>
            </div>
        </section>
    </AppLayout>
</template>
