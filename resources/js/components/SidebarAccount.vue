<script setup lang="ts">
import { computed } from 'vue';
import { router } from '@inertiajs/vue3';
import { ChevronsUpDown, LogOut } from '@lucide/vue';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { t } from '@/i18n';
import { useWorkspaceNavigation } from '@/workspaces/navigation';

const props = defineProps<{ compact?: boolean }>();
const navigation = useWorkspaceNavigation();
const initials = computed(() =>
    (navigation.value?.account.name.trim() || navigation.value?.account.email || '')
        .split(/\s+/)
        .slice(0, 2)
        .map((word) => Array.from(word)[0] ?? '')
        .join('')
        .toLocaleUpperCase(),
);

function logout(): void {
    router.post('/logout');
}
</script>

<template>
    <div v-if="navigation" :class="{ 'border-t pt-3': !props.compact }">
        <DropdownMenu>
            <DropdownMenuTrigger as-child>
                <button
                    type="button"
                    :aria-label="t('nav.account')"
                    class="flex min-h-11 min-w-11 w-full items-center justify-center gap-2 rounded-lg px-2 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
                >
                    <span
                        aria-hidden="true"
                        class="grid size-8 shrink-0 place-items-center rounded-lg bg-accent text-xs font-semibold text-accent-foreground"
                    >
                        {{ initials }}
                    </span>
                    <span v-if="!props.compact" class="min-w-0 flex-1 truncate text-sm font-medium">{{
                        navigation.account.name
                    }}</span>
                    <ChevronsUpDown
                        v-if="!props.compact"
                        aria-hidden="true"
                        class="size-4 shrink-0 text-muted-foreground"
                    />
                </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent
                :align="props.compact ? 'end' : 'start'"
                :side="props.compact ? 'bottom' : 'top'"
                class="w-56"
            >
                <DropdownMenuLabel class="truncate">{{ navigation.account.email }}</DropdownMenuLabel>
                <DropdownMenuLabel v-if="navigation.appVersion" class="pt-0 text-xs font-normal text-muted-foreground">
                    {{ t('nav.appVersion') }} <span class="break-all font-mono">v{{ navigation.appVersion }}</span>
                </DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuItem class="min-h-11" @select="logout">
                    <LogOut aria-hidden="true" />
                    {{ t('nav.signOut') }}
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    </div>
</template>
