<script setup lang="ts">
import { computed } from 'vue';
import { Link, usePage } from '@inertiajs/vue3';
import { FolderKanban, Inbox } from '@lucide/vue';
import BrandMark from '@/components/BrandMark.vue';
import { t } from '@/i18n';

const page = usePage();

const inboxIsActive = computed(() => page.url.startsWith('/dashboard') || page.url.includes('/feedback/'));
const projectsAreActive = computed(() => page.url.startsWith('/projects') && !page.url.includes('/feedback/'));
</script>

<template>
    <aside
        class="flex flex-col gap-5 border-b bg-card px-4 py-4 md:sticky md:top-0 md:h-screen md:border-b-0 md:border-r md:px-5 md:py-6"
    >
        <Link
            href="/dashboard"
            class="w-fit shrink-0 rounded-md focus-visible:outline-2 focus-visible:outline-offset-4"
        >
            <BrandMark />
        </Link>
        <nav :aria-label="t('nav.main')">
            <ul role="list" class="grid grid-cols-2 gap-2 md:flex md:flex-col">
                <li>
                    <Link
                        href="/dashboard"
                        :aria-current="inboxIsActive ? 'page' : undefined"
                        :class="[
                            'flex min-h-11 items-center gap-3 rounded-lg px-3 py-2.5 text-sm transition-colors',
                            inboxIsActive
                                ? 'bg-accent font-medium text-accent-foreground'
                                : 'text-muted-foreground hover:bg-accent/70 hover:text-foreground',
                        ]"
                    >
                        <Inbox aria-hidden="true" />
                        <span>{{ t('nav.inbox') }}</span>
                    </Link>
                </li>
                <li>
                    <Link
                        href="/projects"
                        :aria-current="projectsAreActive ? 'page' : undefined"
                        :class="[
                            'flex min-h-11 items-center gap-3 rounded-lg px-3 py-2.5 text-sm transition-colors',
                            projectsAreActive
                                ? 'bg-accent font-medium text-accent-foreground'
                                : 'text-muted-foreground hover:bg-accent/70 hover:text-foreground',
                        ]"
                    >
                        <FolderKanban aria-hidden="true" />
                        <span>{{ t('nav.projects') }}</span>
                    </Link>
                </li>
            </ul>
        </nav>
    </aside>
</template>
