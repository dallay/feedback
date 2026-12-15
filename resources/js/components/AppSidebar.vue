<script lang="ts" setup>
import { computed } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { FolderKanban, Inbox } from '@lucide/vue';
import WorkspaceSwitcher from '@/components/WorkspaceSwitcher.vue';
import SidebarAccount from '@/components/SidebarAccount.vue';
import BrandMark from '@/components/BrandMark.vue';
import { t } from '@/i18n';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const page = usePage();
const choosingWorkspace = computed(() =>
    ['Workspaces/Index', 'Workspaces/Create', 'Workspaces/BetaWaitlist'].includes(page.component),
);

const inboxIsActive = computed(
    () => page.url.startsWith(workspacePath('/dashboard')) || page.url.includes('/feedback/'),
);
const projectsAreActive = computed(
    () => page.url.startsWith(workspacePath('/projects')) && !page.url.includes('/feedback/'),
);
</script>

<template>
    <aside
        class="flex flex-col gap-2.5 border-b bg-card px-4 py-2.5 md:sticky md:gap-5 md:top-0 md:h-screen md:border-b-0 md:border-r md:px-5 md:py-6"
    >
        <div class="flex items-center justify-between gap-2">
            <Link
                :href="choosingWorkspace ? '/workspaces' : workspacePath('/dashboard')"
                class="w-fit shrink-0 rounded-md focus-visible:outline-2 focus-visible:outline-offset-4"
            >
                <BrandMark />
            </Link>
            <SidebarAccount compact class="md:hidden" />
        </div>
        <WorkspaceSwitcher />
        <nav :aria-label="t('nav.main')">
            <ul v-if="!choosingWorkspace" class="grid grid-cols-2 gap-2 md:flex md:flex-col">
                <li>
                    <Link
                        :aria-current="inboxIsActive ? 'page' : undefined"
                        :class="[
                            'flex min-h-11 items-center gap-3 rounded-lg px-3 py-2.5 text-sm transition-colors',
                            inboxIsActive
                                ? 'bg-accent font-medium text-accent-foreground'
                                : 'text-muted-foreground hover:bg-accent/70 hover:text-foreground',
                        ]"
                        :href="workspacePath('/dashboard')"
                    >
                        <Inbox aria-hidden="true" />
                        <span>{{ t('nav.inbox') }}</span>
                    </Link>
                </li>
                <li>
                    <Link
                        :aria-current="projectsAreActive ? 'page' : undefined"
                        :class="[
                            'flex min-h-11 items-center gap-3 rounded-lg px-3 py-2.5 text-sm transition-colors',
                            projectsAreActive
                                ? 'bg-accent font-medium text-accent-foreground'
                                : 'text-muted-foreground hover:bg-accent/70 hover:text-foreground',
                        ]"
                        :href="workspacePath('/projects')"
                    >
                        <FolderKanban aria-hidden="true" />
                        <span>{{ t('nav.projects') }}</span>
                    </Link>
                </li>
            </ul>
        </nav>
        <SidebarAccount class="hidden md:mt-auto md:block" />
    </aside>
</template>
