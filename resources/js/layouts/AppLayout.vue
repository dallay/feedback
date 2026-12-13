<script setup lang="ts">
import { Head, router } from '@inertiajs/vue3';
import AppSidebar from '@/components/AppSidebar.vue';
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
    <div class="min-h-screen bg-muted/30 text-foreground md:grid md:grid-cols-[16rem_minmax(0,1fr)]">
        <a
            href="#page-title"
            class="sr-only min-h-11 focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-md focus:bg-background focus:px-4 focus:py-2 focus:text-foreground focus:shadow-md focus:outline-2 focus:outline-offset-2 focus:outline-ring"
        >
            {{ t('nav.skipToContent') }}
        </a>
        <AppSidebar />
        <div class="min-w-0">
            <header class="border-b bg-background">
                <div
                    class="mx-auto flex w-full max-w-7xl flex-col gap-4 px-4 py-5 sm:px-6 lg:flex-row lg:items-center lg:justify-between lg:px-8"
                >
                    <div class="flex min-w-0 flex-col gap-1">
                        <h1 id="page-title" tabindex="-1" class="break-words text-2xl font-semibold tracking-tight">
                            {{ title }}
                        </h1>
                        <p v-if="description" class="max-w-3xl text-sm text-muted-foreground">{{ description }}</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                        <LanguageMenu />
                        <ThemeSwitcher />
                        <Button variant="outline" size="sm" @click="logout">{{ t('nav.signOut') }}</Button>
                    </div>
                </div>
            </header>
            <main class="mx-auto flex w-full max-w-7xl flex-col gap-6 px-4 py-6 sm:px-6 lg:px-8 lg:py-8">
                <slot />
            </main>
        </div>
    </div>
</template>
