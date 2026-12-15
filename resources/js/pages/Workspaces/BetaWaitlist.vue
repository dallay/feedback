<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, ref } from 'vue';
import BetaWaitlistActions from '@/components/BetaWaitlistActions.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableRow } from '@/components/ui/table';
import { currentLocale, t } from '@/i18n';
import { invitationRequest } from '@/invitations/client';
import AppLayout from '@/layouts/AppLayout.vue';

type State = 'pending' | 'inviting' | 'queued' | 'discarded';
type Entry = { email: string; requestedAt: number; state: State; workspace: string | null };
type Inbox = { rows: Entry[]; counts: Record<State, number>; truncated: boolean };

const props = defineProps<{
    workspaces: { id: string; slug: string; name: string }[];
    invitesEnabled: boolean;
    csrfToken: string;
}>();
const metricLabels = {
    pending: 'waitlist.pending',
    inviting: 'waitlist.inviting',
    queued: 'waitlist.queued',
    discarded: 'waitlist.discarded',
} as const;
const columns = computed(() => [
    { label: t('waitlist.email') },
    { label: t('waitlist.requested') },
    { label: t('waitlist.state') },
    { label: t('waitlist.actions') },
]);
const inbox = ref<Inbox>();
const query = ref('');
const appliedQuery = ref('');
let submittedQuery = '';
const pending = ref(false);
const busy = ref(false);
const loadError = ref(false);
const outcome = ref<'queued' | 'discarded' | 'failed' | 'conflict'>();
const selected = ref<{ entry: Entry; action: 'invite' | 'discard' }>();
const workspace = ref('');
const confirmation = ref<HTMLElement>();
const heading = ref<HTMLElement>();
const destinationChoices = computed(() => {
    const target = selected.value?.entry.workspace;
    return target ? props.workspaces.filter(({ id }) => id === target) : props.workspaces;
});
const date = computed(() => new Intl.DateTimeFormat(currentLocale.value, { dateStyle: 'medium', timeStyle: 'short' }));
let loadVersion = 0;

function canInvite(entry: Entry): boolean {
    return (
        props.invitesEnabled &&
        (entry.state === 'pending' || entry.state === 'inviting') &&
        props.workspaces.some(({ id }) => !entry.workspace || id === entry.workspace)
    );
}

async function refresh(term = submittedQuery): Promise<void> {
    submittedQuery = term;
    const version = ++loadVersion;
    pending.value = true;
    loadError.value = false;
    try {
        const response = await invitationRequest('/beta-waitlist/search', 'POST', props.csrfToken, { query: term });
        if (!response.ok) throw new Error('Search failed');
        const result = (await response.json()) as Inbox;
        if (version === loadVersion) {
            appliedQuery.value = term;
            inbox.value = result;
        }
    } catch {
        if (version === loadVersion) loadError.value = true;
    } finally {
        if (version === loadVersion) pending.value = false;
    }
}

async function start(entry: Entry, action: 'invite' | 'discard'): Promise<void> {
    selected.value = { entry, action };
    workspace.value = action === 'invite' ? (destinationChoices.value[0]?.slug ?? '') : '';
    if (entry.state === 'pending') workspace.value = '';
    outcome.value = undefined;
    await nextTick();
    confirmation.value?.focus();
}

async function closeConfirmation(): Promise<void> {
    selected.value = undefined;
    await nextTick();
    heading.value?.focus();
}

async function confirm(): Promise<void> {
    const selection = selected.value;
    if (!selection || busy.value || (selection.action === 'invite' && !workspace.value)) return;
    busy.value = true;
    outcome.value = undefined;
    try {
        const payload = {
            email: selection.entry.email,
            ...(selection.action === 'invite'
                ? { workspace: workspace.value, requested_at: String(selection.entry.requestedAt) }
                : {}),
        };
        const response = await invitationRequest(
            `/beta-waitlist/${selection.action}`,
            'POST',
            props.csrfToken,
            payload,
        );
        if (response.status === 409) {
            outcome.value = 'conflict';
        } else if (response.ok) {
            outcome.value = selection.action === 'invite' ? 'queued' : 'discarded';
        } else {
            outcome.value = 'failed';
        }
    } catch {
        outcome.value = 'failed';
    } finally {
        await closeConfirmation();
        await refresh();
        busy.value = false;
    }
}

onMounted(() => refresh(''));
</script>

<template>
    <AppLayout :title="t('waitlist.title')" :description="t('waitlist.description')">
        <div class="mx-auto grid min-w-0 w-full max-w-6xl gap-5">
            <Link href="/workspaces" class="w-fit text-sm font-medium underline">{{ t('workspaces.title') }}</Link>
            <div v-if="inbox" class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                <Card v-for="(label, state) in metricLabels" :key="state" class="min-w-0">
                    <CardHeader><CardTitle class="text-sm">{{ t(label) }}</CardTitle></CardHeader>
                    <CardContent class="text-2xl font-semibold tabular-nums">{{ inbox.counts[state] }}</CardContent>
                </Card>
            </div>

            <section
                aria-labelledby="waitlist-requests"
                class="grid min-w-0 gap-4 rounded-xl border bg-card p-4 sm:p-6"
            >
                <h2 id="waitlist-requests" ref="heading" tabindex="-1" class="text-lg font-semibold">
                    {{ t('waitlist.requests') }}
                </h2>
                <form role="search" class="flex flex-wrap gap-2" @submit.prevent="refresh(query.trim())">
                    <Input
                        v-model="query"
                        type="search"
                        maxlength="254"
                        class="max-w-sm"
                        :aria-label="t('waitlist.search')"
                        :placeholder="t('waitlist.search')"
                    />
                    <Button type="submit" variant="outline">{{ t('waitlist.searchButton') }}</Button>
                </form>

                <div aria-live="polite">
                    <p v-if="outcome === 'queued'">{{ t('waitlist.queuedNotice') }}</p>
                    <p v-else-if="outcome === 'discarded'">{{ t('waitlist.discardNotice') }}</p>
                    <p v-else-if="outcome === 'conflict'">{{ t('waitlist.conflict') }}</p>
                    <p v-else-if="outcome === 'failed'">{{ t('waitlist.failed') }}</p>
                    <p v-if="pending">{{ t('waitlist.loading') }}</p>
                    <p v-else-if="loadError">{{ t('waitlist.unavailable') }}</p>
                </div>

                <form v-if="selected" class="grid gap-3 rounded-lg border bg-background p-4" @submit.prevent="confirm">
                    <h3 ref="confirmation" tabindex="-1" class="break-all font-medium">{{ selected.entry.email }}</h3>
                    <label v-if="selected.action === 'invite'" class="grid gap-1">
                        {{ t('waitlist.workspace') }}
                        <select v-model="workspace" required class="min-h-10 rounded-md border bg-background px-2">
                            <option disabled value="">{{ t('waitlist.choose') }}</option>
                            <option v-for="item in destinationChoices" :key="item.id" :value="item.slug">
                                {{ item.name }}
                            </option>
                        </select>
                    </label>
                    <div class="flex flex-wrap gap-2">
                        <Button type="submit" :disabled="busy || (selected.action === 'invite' && !workspace)">
                            {{ t(selected.action === 'invite' ? 'waitlist.queue' : 'waitlist.discardConfirm') }}
                        </Button>
                        <Button type="button" variant="outline" :disabled="busy" @click="closeConfirmation">{{
                            t('waitlist.cancel')
                        }}</Button>
                    </div>
                </form>

                <p v-if="!invitesEnabled || !workspaces.length" class="text-sm text-muted-foreground">
                    {{ t('waitlist.noDestination') }}
                </p>
                <p v-if="!pending && !loadError && inbox && !inbox.rows.length" class="text-sm text-muted-foreground">
                    {{ t(appliedQuery ? 'waitlist.noMatches' : 'waitlist.noRequests') }}
                </p>
                <ul v-if="inbox?.rows.length" class="grid gap-3 md:hidden">
                    <li v-for="entry in inbox.rows" :key="entry.email" class="grid gap-2 rounded-lg border p-3">
                        <p class="break-all font-medium">{{ entry.email }}</p>
                        <div class="flex flex-wrap items-center justify-between gap-2 text-sm text-muted-foreground">
                            <span>{{ date.format(new Date(entry.requestedAt * 1000)) }}</span>
                            <span>{{ t(metricLabels[entry.state]) }}</span>
                        </div>
                        <BetaWaitlistActions
                            :can-invite="canInvite(entry)"
                            :can-discard="entry.state === 'pending'"
                            :retry="entry.state === 'inviting'"
                            :busy="busy"
                            @invite="start(entry, 'invite')"
                            @discard="start(entry, 'discard')"
                        />
                    </li>
                </ul>
                <div v-if="inbox?.rows.length" class="hidden min-w-0 md:block">
                    <Table :caption="t('waitlist.title')" :columns="columns" class="min-w-[34rem]">
                        <TableBody>
                            <TableRow v-for="entry in inbox.rows" :key="entry.email">
                                <TableCell class="max-w-56 whitespace-normal break-all font-medium">{{
                                    entry.email
                                }}</TableCell>
                                <TableCell>{{ date.format(new Date(entry.requestedAt * 1000)) }}</TableCell>
                                <TableCell>{{ t(metricLabels[entry.state]) }}</TableCell>
                                <TableCell>
                                    <BetaWaitlistActions
                                        :can-invite="canInvite(entry)"
                                        :can-discard="entry.state === 'pending'"
                                        :retry="entry.state === 'inviting'"
                                        :busy="busy"
                                        @invite="start(entry, 'invite')"
                                        @discard="start(entry, 'discard')"
                                    />
                                </TableCell>
                            </TableRow>
                        </TableBody>
                    </Table>
                </div>
                <p v-if="inbox?.truncated" class="text-sm text-muted-foreground">{{ t('waitlist.truncated') }}</p>
                <p class="text-sm text-muted-foreground">{{ t('waitlist.help') }}</p>
            </section>
        </div>
    </AppLayout>
</template>
