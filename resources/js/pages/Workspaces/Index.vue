<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { ArrowUpRight, Layers } from '@lucide/vue';
import AppLayout from '@/layouts/AppLayout.vue';
import { Button } from '@/components/ui/button';
import { t } from '@/i18n';
import { useWorkspaceNavigation } from '@/workspaces/navigation';

const navigation = useWorkspaceNavigation();

defineProps<{
    workspaces: { slug: string; name: string }[];
    invitationWorkspaces?: string[];
    canManageBeta?: boolean;
}>();
</script>

<template>
    <AppLayout :title="t('workspaces.title')" :description="t('workspaces.description')">
        <div class="mx-auto grid min-w-0 w-full max-w-5xl gap-4">
            <div class="flex flex-wrap gap-2">
                <Button as-child variant="outline" class="min-h-11">
                    <Link href="/workspaces/archived">{{ t('workspaceLifecycle.archived') }}</Link>
                </Button>
                <Button v-if="navigation?.canCreate" as-child class="min-h-11">
                    <Link href="/workspaces/new">{{ t('workspaces.create') }}</Link>
                </Button>
                <Button v-if="canManageBeta" as-child variant="outline" class="min-h-11">
                    <Link href="/beta-waitlist">{{ t('waitlist.title') }}</Link>
                </Button>
            </div>
            <p v-if="workspaces.length === 0" class="rounded-xl border bg-card p-5 text-sm text-muted-foreground">
                {{ t('workspaces.empty') }}
            </p>
            <ul v-else class="divide-y rounded-xl border bg-card">
                <li
                    v-for="workspace in workspaces"
                    :key="workspace.slug"
                    class="flex flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2"
                >
                    <Link
                        :href="`/w/${workspace.slug}/dashboard`"
                        class="flex min-h-11 min-w-0 flex-1 items-center gap-2 rounded-md text-sm font-medium hover:underline focus-visible:outline-2 focus-visible:outline-offset-2"
                    >
                        <Layers aria-hidden="true" class="size-4 shrink-0 text-muted-foreground" />
                        <span class="min-w-0 wrap-anywhere">{{ workspace.name }}</span>
                        <ArrowUpRight aria-hidden="true" class="size-3.5 shrink-0 text-muted-foreground" />
                    </Link>
                    <Button as-child size="sm" variant="outline" class="min-h-11">
                        <Link :href="`/w/${workspace.slug}/settings`">{{ t('workspaceLifecycle.settings') }}</Link>
                    </Button>
                    <Button
                        v-if="invitationWorkspaces?.includes(workspace.slug)"
                        as-child
                        size="sm"
                        variant="outline"
                        class="min-h-11"
                    >
                        <Link :href="`/w/${workspace.slug}/invitations`">{{ t('invitations.manage') }}</Link>
                    </Button>
                </li>
            </ul>
        </div>
    </AppLayout>
</template>
