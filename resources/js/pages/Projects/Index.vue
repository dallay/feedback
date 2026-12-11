<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { Project } from '@/types/feedback';
import { t, translateFieldError } from '@/i18n';

const props = defineProps<{ projects: Project[] }>();
const form = useForm({ name: '' });

function updateName(value: string | number): void {
    form.name = String(value);
}

function createProject(): void {
    form.post('/projects', { preserveScroll: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <AppLayout :title="t('projects.title')" :description="t('projects.description')">
        <section id="create-project" class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(18rem,0.8fr)]">
            <Card>
                <CardHeader>
                    <CardTitle>{{ t('projects.createTitle') }}</CardTitle>
                    <CardDescription>{{ t('projects.createDescription') }}</CardDescription>
                </CardHeader>
                <CardContent>
                    <form class="flex flex-col gap-5" @submit.prevent="createProject">
                        <FieldGroup>
                            <Field :data-invalid="form.errors.name ? 'true' : undefined">
                                <FieldLabel for="project-name">{{ t('projects.nameLabel') }}</FieldLabel>
                                <Input
                                    id="project-name"
                                    required
                                    maxlength="120"
                                    :placeholder="t('projects.namePlaceholder')"
                                    :model-value="form.name"
                                    :aria-invalid="Boolean(form.errors.name)"
                                    @update:model-value="updateName"
                                />
                                <FieldError v-if="form.errors.name">{{
                                    translateFieldError('projectName')
                                }}</FieldError>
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
                        <CardTitle>{{ project.name }}</CardTitle>
                        <CardDescription>{{ t('feedback.project') }} {{ project.id }}</CardDescription>
                    </CardHeader>
                    <CardContent>
                        <p class="text-sm text-muted-foreground">{{ t('projects.manageDescription') }}</p>
                    </CardContent>
                    <CardFooter>
                        <Button as-child variant="outline">
                            <Link :href="`/projects/${project.id}`">{{ t('projects.open') }}</Link>
                        </Button>
                    </CardFooter>
                </Card>
            </div>
        </section>
    </AppLayout>
</template>
