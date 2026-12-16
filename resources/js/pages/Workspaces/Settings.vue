<script setup lang="ts">
import { Link } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Field, FieldContent, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { t } from '@/i18n';
import AppLayout from '@/layouts/AppLayout.vue';
import { useLifecycleRequest } from '@/workspaces/lifecycle-client';

const props = defineProps<{
    workspace: { slug: string; name: string };
    viewer: { id: string; canManage: boolean };
    members: { id: string; name: string; role: string }[];
    csrfToken: string;
}>();
const name = ref(props.workspace.name);
watch(
    () => props.workspace.name,
    (value) => {
        name.value = value;
    },
);
const password = ref('');
const showDelete = ref(false);
const { submit, busy, error } = useLifecycleRequest(props.csrfToken);
const base = computed(() => `/w/${encodeURIComponent(props.workspace.slug)}/settings`);
const alone = computed(() => props.members.length === 1);

function changeMember(action: 'remove' | 'transfer', userId: string) {
    if (
        !window.confirm(
            t(action === 'remove' ? 'workspaceLifecycle.confirmRemove' : 'workspaceLifecycle.confirmTransfer'),
        )
    )
        return;
    return submit(`${base.value}/members/${action}`, { userId });
}

function leave() {
    if (!window.confirm(t(alone.value ? 'workspaceLifecycle.confirmArchive' : 'workspaceLifecycle.confirmLeave')))
        return;
    return submit(`${base.value}/leave`);
}

async function erase() {
    const confirmedPassword = password.value;
    password.value = '';
    await submit(`${base.value}/delete`, { password: confirmedPassword });
}
</script>

<template>
    <AppLayout :title="t('workspaceLifecycle.settings')" :description="workspace.name">
        <div class="mx-auto grid w-full min-w-0 max-w-3xl gap-5">
            <Link href="/workspaces" class="w-fit text-sm font-medium underline">{{ t('workspaces.title') }}</Link>
            <p
                v-if="error && error !== 'workspaceLifecycle.invalidPassword'"
                role="alert"
                class="rounded-lg border border-destructive p-3 text-sm text-destructive"
            >
                {{ t(error) }}
            </p>
            <form
                v-if="viewer.canManage"
                class="grid gap-3 rounded-xl border bg-card p-4"
                @submit.prevent="submit(`${base}/rename`, { name })"
            >
                <FieldGroup>
                    <Field orientation="responsive" :data-disabled="busy">
                        <FieldLabel id="workspace-name-label" for="workspace-name">{{
                            t('workspaceLifecycle.name')
                        }}</FieldLabel>
                        <FieldContent>
                            <Input
                                id="workspace-name"
                                aria-labelledby="workspace-name-label"
                                v-model="name"
                                required
                                :disabled="busy"
                            />
                        </FieldContent>
                    </Field>
                    <Button
                        class="w-fit"
                        type="submit"
                        :disabled="busy || !name.trim() || name.trim() === workspace.name"
                        >{{ t('workspaceLifecycle.save') }}</Button
                    >
                </FieldGroup>
            </form>
            <section v-if="viewer.canManage" aria-labelledby="workspace-members" class="rounded-xl border bg-card">
                <h2 id="workspace-members" class="border-b p-4 font-medium">{{ t('workspaceLifecycle.members') }}</h2>
                <ul class="divide-y">
                    <li v-for="member in members" :key="member.id" class="flex flex-wrap items-center gap-2 px-4 py-3">
                        <span class="min-w-0 flex-1 wrap-anywhere text-sm">{{ member.name }}</span>
                        <Badge variant="outline">{{
                            t(member.role === 'owner' ? 'workspaceLifecycle.owner' : 'workspaceLifecycle.member')
                        }}</Badge>
                        <template v-if="viewer.canManage && member.id !== viewer.id">
                            <Button
                                v-if="member.role !== 'owner'"
                                size="sm"
                                variant="outline"
                                :disabled="busy"
                                @click="changeMember('transfer', member.id)"
                                >{{ t('workspaceLifecycle.transfer') }}</Button
                            >
                            <Button
                                v-if="member.role !== 'owner'"
                                size="sm"
                                variant="outline"
                                :disabled="busy"
                                @click="changeMember('remove', member.id)"
                                >{{ t('workspaceLifecycle.remove') }}</Button
                            >
                        </template>
                    </li>
                </ul>
            </section>
            <section aria-labelledby="workspace-close" class="grid gap-3 rounded-xl border bg-card p-4">
                <h2 id="workspace-close" class="font-medium">{{ t('workspaceLifecycle.close') }}</h2>
                <p class="text-sm text-muted-foreground">{{ t('workspaceLifecycle.closeDescription') }}</p>
                <div class="flex flex-wrap gap-2">
                    <Button variant="outline" :disabled="busy" @click="leave">{{
                        t('workspaceLifecycle.leave')
                    }}</Button>
                    <Button
                        v-if="viewer.canManage && alone && !showDelete"
                        variant="destructive"
                        :disabled="busy"
                        @click="showDelete = true"
                        >{{ t('workspaceLifecycle.erase') }}</Button
                    >
                </div>
                <form
                    v-if="viewer.canManage && alone && showDelete"
                    class="grid gap-3 rounded-lg border border-destructive p-3"
                    @submit.prevent="erase"
                >
                    <p class="text-sm">{{ t('workspaceLifecycle.eraseDescription') }}</p>
                    <FieldGroup>
                        <Field
                            orientation="responsive"
                            :data-disabled="busy"
                            :data-invalid="error === 'workspaceLifecycle.invalidPassword'"
                        >
                            <FieldLabel id="workspace-delete-password-label" for="workspace-delete-password">{{
                                t('workspaceLifecycle.password')
                            }}</FieldLabel>
                            <FieldContent>
                                <Input
                                    id="workspace-delete-password"
                                    aria-labelledby="workspace-delete-password-label"
                                    v-model="password"
                                    type="password"
                                    autocomplete="current-password"
                                    required
                                    :disabled="busy"
                                    :aria-invalid="error === 'workspaceLifecycle.invalidPassword' || undefined"
                                />
                                <FieldError v-if="error === 'workspaceLifecycle.invalidPassword'">
                                    {{ t('workspaceLifecycle.invalidPassword') }}
                                </FieldError>
                            </FieldContent>
                        </Field>
                    </FieldGroup>
                    <div class="flex flex-wrap gap-2">
                        <Button type="submit" variant="destructive" :disabled="busy || !password">{{
                            t('workspaceLifecycle.confirmDelete')
                        }}</Button>
                        <Button
                            type="button"
                            variant="outline"
                            :disabled="busy"
                            @click="
                                showDelete = false;
                                password = '';
                            "
                            >{{ t('workspaceLifecycle.cancel') }}</Button
                        >
                    </div>
                </form>
            </section>
        </div>
    </AppLayout>
</template>
