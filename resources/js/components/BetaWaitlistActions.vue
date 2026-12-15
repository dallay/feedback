<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { t } from '@/i18n';

defineProps<{
    canInvite: boolean;
    canDiscard: boolean;
    retry: boolean;
    busy: boolean;
}>();
defineEmits<{ invite: []; discard: [] }>();
</script>

<template>
    <div v-if="canInvite || canDiscard" class="flex flex-wrap gap-2">
        <Button v-if="canInvite" type="button" variant="outline" size="sm" :disabled="busy" @click="$emit('invite')">
            {{ t(retry ? 'waitlist.retry' : 'waitlist.invite') }}
        </Button>
        <Button v-if="canDiscard" type="button" variant="ghost" size="sm" :disabled="busy" @click="$emit('discard')">
            {{ t('waitlist.discard') }}
        </Button>
    </div>
</template>
