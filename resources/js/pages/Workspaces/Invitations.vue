<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { ref } from 'vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import AppLayout from '@/layouts/AppLayout.vue';
import { t } from '@/i18n';
import { Badge } from '@/components/ui/badge';
import { useWorkspaceNavigation } from '@/workspaces/navigation';

import { invitationRequest } from '@/invitations/client';

const navigation = useWorkspaceNavigation();

const props = defineProps<{
    invitations: {
        id: number;
        email: string;
        expiresAt: string;
        state: 'accepted' | 'expired' | 'pending' | 'revoked' | 'queued' | 'sending' | 'failed' | 'unconfirmed';
    }[];
    endpoint: string;
    csrfToken: string;
}>();
const email = ref('');
const busy = ref(false);
const failed = ref(false);
const status = ref('');
const rows = ref(props.invitations.map((invite) => ({ ...invite })));

const states = {
    accepted: 'invitations.stateAccepted',
    expired: 'invitations.stateExpired',
    pending: 'invitations.statePending',
    revoked: 'invitations.stateRevoked',
    queued: 'invitations.stateQueued',
    sending: 'invitations.stateSending',
    failed: 'invitations.stateFailed',
    unconfirmed: 'invitations.stateUnconfirmed',
} as const;

async function issue(): Promise<void> {
    if (busy.value) return;
    busy.value = true;
    failed.value = false;
    status.value = '';
    try {
        const response = await invitationRequest(props.endpoint, 'POST', props.csrfToken, { email: email.value });
        if (!response.ok) {
            failed.value = true;
            return;
        }
        status.value = t('invitations.queued');
        // The list is server-owned; refresh without putting contact data in a URL.
        email.value = '';
        // Inertia's router refresh preserves status and picks up the persisted ID.
        router.reload({
            only: ['invitations'],
            onSuccess: (page) => {
                const invites = page.props.invitations as typeof props.invitations;
                rows.value = invites.map((invite) => ({ ...invite }));
            },
        });
    } catch {
        failed.value = true;
    } finally {
        busy.value = false;
    }
}

async function revoke(id: number): Promise<void> {
    if (busy.value) return;
    busy.value = true;
    failed.value = false;
    status.value = '';
    try {
        const response = await invitationRequest(`${props.endpoint}/${id}`, 'DELETE', props.csrfToken);
        if (!response.ok) {
            failed.value = true;
            return;
        }
        rows.value = rows.value.map((row) => (row.id === id ? { ...row, state: 'revoked' } : row));
        status.value = t('invitations.revoked');
    } catch {
        failed.value = true;
    } finally {
        busy.value = false;
    }
}
</script>

<template>
    <AppLayout :title="t('invitations.manage')" :description="t('invitations.manageDescription')">
        <div class="mx-auto grid w-full max-w-3xl gap-6">
            <Link href="/workspaces" class="w-fit text-sm font-medium underline">{{ t('workspaces.title') }} </Link>
            <section aria-labelledby="invitation-destination" class="grid gap-3 rounded-xl border bg-card p-4">
                <div>
                    <p class="text-xs font-medium text-muted-foreground">{{ t('invitations.destination') }}</p>
                    <h2 id="invitation-destination" class="wrap-anywhere text-base font-semibold">
                        {{ navigation?.active?.name }}
                    </h2>
                </div>
                <form class="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end" @submit.prevent="issue">
                    <label class="grid gap-2 text-sm font-medium">
                        {{ t('auth.email') }}
                        <Input v-model="email" name="email" type="email" maxlength="254" required />
                    </label>
                    <Button type="submit" :disabled="busy" class="min-h-11">{{ t('invitations.send') }}</Button>
                </form>
            </section>
            <output v-if="status" class="block text-sm text-muted-foreground">{{ status }}</output>
            <p v-if="failed" role="alert" class="text-sm text-destructive">{{ t('invitations.managementFailed') }}</p>
            <p v-if="rows.length === 0" class="rounded-lg border bg-card p-5 text-sm text-muted-foreground">
                {{ t('invitations.empty') }}
            </p>
            <ul v-else class="divide-y rounded-lg border bg-card">
                <li
                    v-for="invite in rows"
                    :key="invite.id"
                    class="flex flex-wrap items-center justify-between gap-3 p-4"
                >
                    <span class="min-w-0 break-all text-sm font-medium">{{ invite.email }}</span>
                    <Badge :variant="['failed', 'unconfirmed'].includes(invite.state) ? 'destructive' : 'outline'">
                        {{ t(states[invite.state]) }}
                    </Badge>
                    <Button
                        v-if="['pending', 'queued', 'sending'].includes(invite.state)"
                        type="button"
                        variant="outline"
                        :disabled="busy"
                        @click="revoke(invite.id)"
                    >
                        {{ t('invitations.revoke') }}
                    </Button>
                </li>
            </ul>
        </div>
    </AppLayout>
</template>
