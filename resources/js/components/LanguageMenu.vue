<script setup lang="ts">
import { Languages } from '@lucide/vue';
import { computed } from 'vue';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuLabel,
    DropdownMenuRadioGroup,
    DropdownMenuRadioItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { currentLocale, setLocale, t } from '@/i18n';

const languages = [
    { value: 'en', name: 'English', code: 'EN' },
    { value: 'es', name: 'Español', code: 'ES' },
] as const;

const languageButtonLabel = computed(() => `${t('language.label')}: ${currentLocale.value.toUpperCase()}`);

function updateLocale(locale: unknown): void {
    if (locale === 'en' || locale === 'es') {
        setLocale(locale);
    }
}
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button variant="outline" size="sm" :aria-label="languageButtonLabel">
                <Languages aria-hidden="true" />
                {{ currentLocale.toUpperCase() }}
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="min-w-44">
            <DropdownMenuRadioGroup :model-value="currentLocale" @update:model-value="updateLocale">
                <DropdownMenuGroup>
                    <DropdownMenuLabel>{{ t('language.label') }}</DropdownMenuLabel>
                    <DropdownMenuRadioItem v-for="language in languages" :key="language.value" :value="language.value">
                        {{ language.name }}
                        <span class="ml-auto text-xs text-muted-foreground">{{ language.code }}</span>
                    </DropdownMenuRadioItem>
                </DropdownMenuGroup>
            </DropdownMenuRadioGroup>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
