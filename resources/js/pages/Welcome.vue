<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';
import BrandMark from '@/components/BrandMark.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import LanguageSwitcher from '@/components/LanguageSwitcher.vue';
import { t } from '@/i18n';
</script>

<template>
    <Head :title="t('welcome.title')" />
    <main class="relative flex min-h-screen items-center justify-center bg-background px-6 py-12 text-foreground">
        <div class="absolute right-6 top-6">
            <LanguageSwitcher />
        </div>
        <Card class="w-full max-w-xl">
            <CardHeader>
                <BrandMark class="mb-2" />
                <CardTitle class="text-3xl tracking-tight">{{ t('welcome.title') }}</CardTitle>
                <CardDescription>{{ t('welcome.description') }}</CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-6">
                <p class="text-sm leading-6 text-muted-foreground">{{ t('welcome.instructions') }}</p>
                <Button as-child class="w-fit">
                    <Link href="/login">{{ t('welcome.signIn') }}</Link>
                </Button>
            </CardContent>
        </Card>
    </main>
</template>
