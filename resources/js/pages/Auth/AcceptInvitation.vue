<script setup lang="ts">
import { Head } from '@inertiajs/vue3';
import { onMounted, ref } from 'vue';
import BrandMark from '@/components/BrandMark.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { t } from '@/i18n';
import { invitationRequest, inviteDestination, takeInvitationToken } from '@/invitations/client';

const props = defineProps<{ authenticated: boolean; csrfToken: string }>();
const token = ref('');
const ready = ref(false);
const busy = ref(false);
const failed = ref(false);
const name = ref('');
const password = ref('');

onMounted(() => {
    token.value = takeInvitationToken();
    ready.value = true;
});

async function submit(): Promise<void> {
    if (!token.value || busy.value) return;
    busy.value = true;
    failed.value = false;
    try {
        const payload: Record<string, string> = props.authenticated
            ? { token: token.value }
            : {
                  token: token.value,
                  name: name.value,
                  password: password.value,
              };
        const response = await invitationRequest('/invitations/accept', 'POST', props.csrfToken, payload);
        const destination = response.ok ? inviteDestination(await response.json()) : undefined;
        if (destination) {
            token.value = '';
            window.location.replace(destination);
            return;
        }
        failed.value = true;
    } catch {
        failed.value = true;
    } finally {
        password.value = '';
        busy.value = false;
    }
}
</script>

<template>
    <Head>
        <title>{{ t('invitations.acceptTitle') }}</title>
    </Head>
    <main class="flex min-h-screen items-center justify-center bg-background px-6 py-12 text-foreground">
        <Card class="w-full max-w-md">
            <CardHeader>
                <BrandMark class="mb-2" />
                <CardTitle class="text-2xl">{{ t('invitations.acceptTitle') }}</CardTitle>
                <CardDescription>{{ t('invitations.acceptDescription') }}</CardDescription>
            </CardHeader>
            <CardContent v-if="ready" class="space-y-5">
                <output v-if="!token" class="block rounded-md border p-3 text-sm text-muted-foreground">
                    {{ t('invitations.reopen') }}
                </output>
                <form v-else class="flex flex-col gap-5" @submit.prevent="submit">
                    <template v-if="!authenticated">
                        <label class="grid gap-2 text-sm font-medium">
                            {{ t('invitations.name') }}
                            <Input v-model="name" name="name" autocomplete="name" required maxlength="120" />
                        </label>
                        <label class="grid gap-2 text-sm font-medium">
                            {{ t('auth.password') }}
                            <Input
                                v-model="password"
                                name="password"
                                type="password"
                                autocomplete="new-password"
                                required
                                minlength="12"
                                maxlength="72"
                            />
                        </label>
                    </template>
                    <p v-if="failed" class="text-sm text-destructive" role="alert">{{ t('invitations.linkFailed') }}</p>
                    <Button type="submit" :disabled="busy">{{ t('invitations.join') }}</Button>
                </form>
                <p v-if="!authenticated" class="text-sm text-muted-foreground">
                    {{ t('invitations.existing') }}
                    <a class="font-medium text-foreground underline" href="/login">{{ t('auth.signIn') }}</a>
                </p>
            </CardContent>
        </Card>
    </main>
</template>
