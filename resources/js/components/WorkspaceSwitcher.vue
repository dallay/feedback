<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { Check, ChevronsUpDown, Layers, Mail, Plus } from '@lucide/vue';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { t } from '@/i18n';
import { useWorkspaceNavigation } from '@/workspaces/navigation';

const navigation = useWorkspaceNavigation();
</script>

<template>
    <DropdownMenu v-if="navigation">
        <DropdownMenuTrigger as-child>
            <button
                type="button"
                :aria-label="
                    navigation.active ? t('workspaces.switch') + ': ' + navigation.active.name : t('workspaces.switch')
                "
                class="flex min-h-11 w-full items-center gap-2 rounded-lg border px-3 text-left text-sm hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
            >
                <Layers aria-hidden="true" class="size-4 shrink-0" />
                <span class="min-w-0 flex-1 truncate font-medium">{{
                    navigation.active?.name ?? t('workspaces.title')
                }}</span>
                <ChevronsUpDown aria-hidden="true" class="size-4 shrink-0 text-muted-foreground" />
            </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" class="w-56">
            <DropdownMenuItem v-for="workspace in navigation.items" :key="workspace.slug" as-child>
                <Link
                    :aria-current="workspace.slug === navigation.active?.slug ? 'true' : undefined"
                    :href="`/w/${workspace.slug}/dashboard`"
                    class="min-h-11"
                >
                    <span class="min-w-0 flex-1 truncate">{{ workspace.name }}</span>
                    <Check v-if="workspace.slug === navigation.active?.slug" aria-hidden="true" />
                </Link>
            </DropdownMenuItem>
            <DropdownMenuSeparator v-if="navigation.items.length" />
            <DropdownMenuItem v-if="navigation.active && navigation.canManageInvitations" as-child>
                <Link :href="`/w/${navigation.active.slug}/invitations`" class="min-h-11">
                    <Mail aria-hidden="true" />
                    {{ t('invitations.manage') }}
                </Link>
            </DropdownMenuItem>
            <DropdownMenuItem v-if="navigation.canCreate" as-child>
                <Link href="/workspaces/new" class="min-h-11">
                    <Plus aria-hidden="true" />
                    {{ t('workspaces.create') }}
                </Link>
            </DropdownMenuItem>
            <DropdownMenuItem as-child>
                <Link href="/workspaces" class="min-h-11">{{ t('workspaces.title') }}</Link>
            </DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
