<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import { t } from '@/i18n';

defineProps<{
    workspaces: { slug: string; name: string }[];
    invitationWorkspaces?: string[];
    canManageBeta?: boolean;
}>();
</script>

<template>
    <AppLayout :title="t('workspaces.title')" :description="t('workspaces.description')">
        <Link
            v-if="canManageBeta"
            href="/beta-waitlist"
            class="mb-5 inline-flex w-fit rounded-lg border bg-card px-4 py-3 text-sm font-medium hover:bg-accent"
        >
            {{ t('waitlist.title') }}
        </Link>
        <p v-if="workspaces.length === 0" class="rounded-lg border bg-card p-5 text-sm text-muted-foreground">
            {{ t('workspaces.empty') }}
        </p>
        <ul v-else class="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            <li v-for="workspace in workspaces" :key="workspace.slug" class="grid gap-2">
                <Link
                    :href="`/w/${workspace.slug}/dashboard`"
                    class="flex min-h-14 items-center justify-between gap-4 rounded-lg border bg-card px-4 py-3 text-sm font-medium hover:bg-accent focus-visible:outline-2 focus-visible:outline-offset-2"
                >
                    <span class="min-w-0 break-words">{{ workspace.name }}</span>
                    <span aria-hidden="true">→</span>
                </Link>
                <Link
                    v-if="invitationWorkspaces?.includes(workspace.slug)"
                    :href="`/w/${workspace.slug}/invitations`"
                    class="w-fit px-1 text-sm font-medium underline"
                >
                    {{ t('invitations.manage') }}
                </Link>
            </li>
        </ul>
    </AppLayout>
</template>
