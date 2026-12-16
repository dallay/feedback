<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Button } from '@/components/ui/button';
import { t } from '@/i18n';
import AppLayout from '@/layouts/AppLayout.vue';
import { useLifecycleRequest } from '@/workspaces/lifecycle-client';

const props = defineProps<{
    workspaces: { slug: string; name: string; purgeAt: number }[];
    csrfToken: string;
}>();
const { submit, busy, error } = useLifecycleRequest(props.csrfToken);
function purgeDate(value: number) {
    return new Date(value * 1000).toLocaleDateString(document.documentElement.lang);
}
</script>

<template>
    <AppLayout :title="t('workspaceLifecycle.archived')" :description="t('workspaceLifecycle.archivedDescription')">
        <div class="mx-auto grid w-full min-w-0 max-w-3xl gap-4">
            <Link href="/workspaces" class="w-fit text-sm font-medium underline">{{ t('workspaces.title') }}</Link>
            <p v-if="error" role="alert" class="rounded-lg border border-destructive p-3 text-sm text-destructive">
                {{ t(error) }}
            </p>
            <p v-if="workspaces.length === 0" class="rounded-xl border bg-card p-4 text-sm text-muted-foreground">
                {{ t('workspaceLifecycle.archivedEmpty') }}
            </p>
            <ul v-else class="divide-y rounded-xl border bg-card">
                <li v-for="workspace in workspaces" :key="workspace.slug" class="flex flex-wrap items-center gap-3 p-4">
                    <div class="min-w-0 flex-1">
                        <div class="wrap-anywhere text-sm font-medium">{{ workspace.name }}</div>
                        <div class="text-sm text-muted-foreground">
                            {{ t('workspaceLifecycle.purgeAt') }}
                            <time :datetime="new Date(workspace.purgeAt * 1000).toISOString()">{{
                                purgeDate(workspace.purgeAt)
                            }}</time>
                        </div>
                    </div>
                    <Button
                        variant="outline"
                        :disabled="busy"
                        @click="submit(`/workspaces/archived/${encodeURIComponent(workspace.slug)}/restore`)"
                        >{{ t('workspaceLifecycle.restore') }}</Button
                    >
                </li>
            </ul>
        </div>
    </AppLayout>
</template>
