<script lang="ts" setup>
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
        :aria-label="t('language.label')"
        :model-value="currentLocale"
        size="sm"
        type="single"
        variant="outline"
        @update:model-value="updateLocale"
    >
        <ToggleGroupItem value="en">EN</ToggleGroupItem>
        <ToggleGroupItem value="es">ES</ToggleGroupItem>
    </ToggleGroup>
</template>
