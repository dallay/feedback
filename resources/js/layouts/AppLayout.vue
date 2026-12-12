<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import BrandMark from '@/components/BrandMark.vue';
import { Button } from '@/components/ui/button';
import LanguageMenu from '@/components/LanguageMenu.vue';
import ThemeSwitcher from '@/components/ThemeSwitcher.vue';
import { t } from '@/i18n';

defineProps<{
    title: string;
    description?: string;
}>();

function logout(): void {
    router.post('/logout');
}
</script>

<template>
    <Head :title="title" />
    <div class="min-h-screen bg-background text-foreground">
        <header class="border-b bg-card">
            <div class="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-6 px-6 py-4">
                <Link href="/dashboard"><BrandMark /></Link>
                <div class="flex flex-wrap items-center gap-4">
                    <div class="flex items-center gap-2">
                        <LanguageMenu />
                        <ThemeSwitcher />
                    </div>
                    <nav :aria-label="t('nav.main')" class="flex flex-wrap items-center gap-2">
                        <Link
                            href="/dashboard"
                            class="rounded-md px-3 py-2 text-sm text-muted-foreground hover:text-foreground"
                        >
                            {{ t('nav.inbox') }}
                        </Link>
                        <Link
                            href="/projects"
                            class="rounded-md px-3 py-2 text-sm text-muted-foreground hover:text-foreground"
                        >
                            {{ t('nav.projects') }}
                        </Link>
                        <Button variant="outline" size="sm" @click="logout">{{ t('nav.signOut') }}</Button>
                    </nav>
                </div>
            </div>
        </header>
        <main class="mx-auto flex w-full max-w-6xl flex-col gap-8 px-6 py-10">
            <section class="flex flex-col gap-2">
                <h1 class="text-3xl font-semibold tracking-tight">{{ title }}</h1>
                <p v-if="description" class="max-w-3xl text-sm text-muted-foreground">{{ description }}</p>
            </section>
            <slot />
        </main>
    </div>
</template>
