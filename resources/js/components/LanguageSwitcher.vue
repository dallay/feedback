<script setup lang="ts">
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { currentLocale, setLocale, t } from '@/i18n';

function updateLocale(locale: unknown): void {
    if (locale === 'en' || locale === 'es') {
        setLocale(locale);
    }
}
</script>

<template>
    <ToggleGroup
        type="single"
        variant="outline"
        size="sm"
        :model-value="currentLocale"
        :aria-label="t('language.label')"
        @update:model-value="updateLocale"
    >
        <ToggleGroupItem value="en">EN</ToggleGroupItem>
        <ToggleGroupItem value="es">ES</ToggleGroupItem>
    </ToggleGroup>
</template>
