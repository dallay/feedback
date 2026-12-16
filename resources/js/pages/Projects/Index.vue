<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { CodeXml, Ellipsis, ExternalLink, Globe, Search } from '@lucide/vue';
import { computed, ref } from 'vue';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableRow } from '@/components/ui/table';
import { formatDate, t, type TranslationKey } from '@/i18n';
import AppLayout from '@/layouts/AppLayout.vue';
import type { Project } from '@/types/feedback';
import { useWorkspacePath } from '@/workspaces/paths';
import CreateProjectDialog from './CreateProjectDialog.vue';
import { projectEmbedSnippet } from './embed-snippet';

const props = defineProps<{ projects: Project[]; canCreateProject: boolean }>();
const workspacePath = useWorkspacePath();
const search = ref('');
const copyMessage = ref<TranslationKey>();
const columns = computed(() => [
    { label: t('feedback.project'), class: 'pl-3 sm:w-full sm:pl-4' },
    { label: t('projects.updated'), class: 'hidden sm:table-cell' },
    { label: t('projects.actions'), class: 'w-21 pr-3 text-right sm:w-auto sm:pr-4' },
]);
const projects = computed(() => {
    const query = search.value.trim().toLocaleLowerCase();
    return props.projects.filter(({ name, id }) =>
        [name.toLocaleLowerCase(), String(id), '#' + id].some((value) => value.includes(query)),
    );
});

function updateSearch(value: string | number): void {
    search.value = String(value);
}

function projectUrl(id: number): string {
    return workspacePath('/projects/' + id);
}

function openProject(event: MouseEvent, id: number): void {
    const target = event.target;
    if (target instanceof Element && target.closest('a, button')) {
        return;
    }

    router.visit(projectUrl(id));
}

async function copyWidget(id: number): Promise<void> {
    copyMessage.value = undefined;
    try {
        await navigator.clipboard.writeText(projectEmbedSnippet(window.location.origin, id));
        copyMessage.value = 'projectShow.snippetCopied';
    } catch {
        copyMessage.value = 'projectShow.clipboardUnavailable';
    }
}
</script>

<template>
    <AppLayout :title="t('projects.title')" :description="t('projects.description')">
        <section data-tour="projects-list" class="flex min-w-0 flex-col gap-3">
            <div class="flex flex-wrap items-center justify-between gap-2.5">
                <div v-if="props.projects.length" class="relative min-w-36 flex-1 sm:max-w-72">
                    <Search
                        aria-hidden="true"
                        class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                    />
                    <Input
                        type="search"
                        class="h-11 pl-9"
                        :aria-label="t('projects.search')"
                        :placeholder="t('projects.search')"
                        :model-value="search"
                        @update:model-value="updateSearch"
                    />
                </div>
                <CreateProjectDialog v-if="props.canCreateProject" />
            </div>
            <div v-if="props.projects.length" class="min-w-0 overflow-hidden rounded-xl border bg-card">
                <Table :caption="t('projects.title')" :columns="columns" class="table-fixed sm:table-auto">
                    <TableBody>
                        <TableRow
                            v-for="project in projects"
                            :key="project.id"
                            class="cursor-pointer last:border-b-0"
                            @click="openProject($event, project.id)"
                        >
                            <TableCell class="pl-3 whitespace-normal sm:pl-4">
                                <Link
                                    :href="projectUrl(project.id)"
                                    class="inline-flex min-h-9 items-center rounded-sm font-medium wrap-anywhere hover:underline focus-visible:outline-2 focus-visible:outline-offset-2"
                                >
                                    {{ project.name }}
                                </Link>
                                <span class="ml-2 text-xs text-muted-foreground">#{{ project.id }}</span>
                            </TableCell>
                            <TableCell class="hidden text-muted-foreground sm:table-cell">
                                <time :datetime="project.updated_at">{{ formatDate(project.updated_at) }}</time>
                            </TableCell>
                            <TableCell class="w-21 pr-3 text-right sm:w-auto sm:pr-4">
                                <DropdownMenu>
                                    <DropdownMenuTrigger as-child>
                                        <Button
                                            variant="ghost"
                                            size="icon"
                                            class="min-h-11 min-w-11"
                                            :aria-label="t('projects.actionsFor') + ' ' + project.name"
                                        >
                                            <Ellipsis aria-hidden="true" />
                                        </Button>
                                    </DropdownMenuTrigger>
                                    <DropdownMenuContent align="end" class="w-max min-w-48">
                                        <DropdownMenuGroup>
                                            <DropdownMenuItem as-child class="min-h-10">
                                                <Link :href="projectUrl(project.id)">
                                                    <ExternalLink aria-hidden="true" />
                                                    {{ t('projects.open') }}
                                                </Link>
                                            </DropdownMenuItem>
                                            <DropdownMenuItem v-if="props.canCreateProject" as-child class="min-h-10">
                                                <Link
                                                    :href="projectUrl(project.id) + '?tab=installation#project-origins'"
                                                >
                                                    <Globe aria-hidden="true" />
                                                    {{ t('projects.manageOrigins') }}
                                                </Link>
                                            </DropdownMenuItem>
                                            <DropdownMenuItem class="min-h-10" @select="copyWidget(project.id)">
                                                <CodeXml aria-hidden="true" />
                                                {{ t('projectShow.copySnippet') }}
                                            </DropdownMenuItem>
                                        </DropdownMenuGroup>
                                    </DropdownMenuContent>
                                </DropdownMenu>
                            </TableCell>
                        </TableRow>
                    </TableBody>
                </Table>
                <div v-if="!projects.length" class="flex flex-col items-center gap-2 p-6 text-center">
                    <p role="status" class="text-sm text-muted-foreground">{{ t('projects.noMatches') }}</p>
                    <Button variant="outline" class="min-h-11" @click="search = ''">{{
                        t('projects.clearSearch')
                    }}</Button>
                </div>
            </div>
            <Empty v-else class="rounded-xl border bg-card py-10">
                <EmptyHeader>
                    <EmptyTitle>{{ t('projects.emptyTitle') }}</EmptyTitle>
                    <EmptyDescription v-if="props.canCreateProject">{{
                        t('projects.emptyDescription')
                    }}</EmptyDescription>
                </EmptyHeader>
            </Empty>
            <p role="status" class="min-h-5 text-sm text-muted-foreground">{{ copyMessage ? t(copyMessage) : '' }}</p>
        </section>
    </AppLayout>
</template>
