<script setup lang="ts">
import { Monitor, Moon, Sun } from '@lucide/vue';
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
import { t } from '@/i18n';
import { resolvedTheme, setThemeMode, themeMode } from '@/theme';

const options = [
    { value: 'light', label: 'theme.light', icon: Sun },
    { value: 'dark', label: 'theme.dark', icon: Moon },
    { value: 'system', label: 'theme.system', icon: Monitor },
] as const;

function updateTheme(mode: unknown): void {
    if (mode === 'light' || mode === 'dark' || mode === 'system') {
        setThemeMode(mode);
    }
}
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger as-child>
            <Button variant="outline" size="icon" :aria-label="t('theme.toggle')">
                <Moon v-if="resolvedTheme === 'dark'" aria-hidden="true" />
                <Sun v-else aria-hidden="true" />
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="min-w-40">
            <DropdownMenuRadioGroup :model-value="themeMode" @update:model-value="updateTheme">
                <DropdownMenuGroup>
                    <DropdownMenuLabel>{{ t('theme.label') }}</DropdownMenuLabel>
                    <DropdownMenuRadioItem v-for="option in options" :key="option.value" :value="option.value">
                        <component :is="option.icon" aria-hidden="true" />
                        {{ t(option.label) }}
                    </DropdownMenuRadioItem>
                </DropdownMenuGroup>
            </DropdownMenuRadioGroup>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
