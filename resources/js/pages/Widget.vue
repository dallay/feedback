<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { Head } from '@inertiajs/vue3';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { normalizeLocale, setLocale, t, translateFieldError } from '@/i18n';

const props = defineProps<{
    projectId: number;
    allowedOrigins: string[];
}>();

const widgetLocale = normalizeLocale(
    typeof window === 'undefined' ? null : new URLSearchParams(window.location.search).get('locale'),
);
setLocale(widgetLocale, false);

const parentOrigin = ref<string | null>(null);
const message = ref('');
const email = ref('');
const messageError = ref('');
const emailError = ref('');
const requestError = ref('');
const successMessage = ref('');
const isSubmitting = ref(false);
let responseTimeout: ReturnType<typeof setTimeout> | undefined;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null;
}

function hasFieldError(payload: Record<string, unknown>, field: 'message' | 'email'): boolean {
    if (!isRecord(payload.errors) || !Array.isArray(payload.errors[field])) {
        return false;
    }

    const [error] = payload.errors[field];
    return typeof error === 'string';
}

function handleParentMessage(event: MessageEvent<unknown>): void {
    if (event.source !== window.parent || !props.allowedOrigins.includes(event.origin) || !isRecord(event.data)) {
        return;
    }

    if (event.data.type === 'feedback:init') {
        parentOrigin.value = event.origin;
        return;
    }

    if (event.origin !== parentOrigin.value || event.data.type !== 'feedback:response' || typeof event.data.ok !== 'boolean') {
        return;
    }

    if (responseTimeout) {
        clearTimeout(responseTimeout);
    }

    isSubmitting.value = false;

    if (event.data.ok) {
        successMessage.value = t('widget.success');
        messageError.value = '';
        emailError.value = '';
        requestError.value = '';
        message.value = '';
        email.value = '';
        return;
    }

    messageError.value = hasFieldError(event.data, 'message') ? translateFieldError('feedbackMessage') : '';
    emailError.value = hasFieldError(event.data, 'email') ? translateFieldError('feedbackEmail') : '';
    requestError.value = messageError.value || emailError.value ? '' : t('widget.requestFailed');
}

function submit(): void {
    const targetOrigin = parentOrigin.value;

    if (!targetOrigin || !props.allowedOrigins.includes(targetOrigin)) {
        requestError.value = t('widget.openAllowed');
        return;
    }

    if (!message.value.trim()) {
        messageError.value = t('widget.messageRequired');
        return;
    }

    if (message.value.length > 2000) {
        messageError.value = t('widget.messageTooLong');
        return;
    }

    if (email.value.length > 254) {
        emailError.value = t('widget.emailTooLong');
        return;
    }

    isSubmitting.value = true;
    messageError.value = '';
    emailError.value = '';
    requestError.value = '';
    successMessage.value = '';

    window.parent.postMessage(
        {
            type: 'feedback:submit',
            message: message.value,
            email: email.value.trim() || undefined,
        },
        targetOrigin,
    );

    responseTimeout = setTimeout(() => {
        isSubmitting.value = false;
        requestError.value = t('widget.timedOut');
    }, 15000);
}

onMounted(() => window.addEventListener('message', handleParentMessage));
onUnmounted(() => {
    window.removeEventListener('message', handleParentMessage);
    if (responseTimeout) {
        clearTimeout(responseTimeout);
    }
});
</script>

<template>
    <Head :title="t('widget.title')" />
    <main class="min-h-screen bg-background p-4 text-foreground">
        <Card class="mx-auto w-full max-w-lg">
            <CardHeader>
                <CardTitle>{{ t('widget.title') }}</CardTitle>
                <CardDescription>{{ t('widget.description') }}</CardDescription>
            </CardHeader>
            <CardContent class="flex flex-col gap-4">
                <p v-if="!parentOrigin" role="status" class="text-sm text-muted-foreground">
                    {{ t('widget.openAllowed') }}
                </p>
                <form v-else class="flex flex-col gap-5" @submit.prevent="submit">
                    <FieldGroup>
                        <Field :data-invalid="messageError ? 'true' : undefined">
                            <FieldLabel for="feedback-message">{{ t('widget.messageLabel') }}</FieldLabel>
                            <Textarea
                                id="feedback-message"
                                required
                                maxlength="2000"
                                rows="5"
                                :placeholder="t('widget.messagePlaceholder')"
                                :model-value="message"
                                :aria-invalid="Boolean(messageError)"
                                @update:model-value="message = String($event)"
                            />
                            <FieldError v-if="messageError">{{ messageError }}</FieldError>
                        </Field>
                        <Field :data-invalid="emailError ? 'true' : undefined">
                            <FieldLabel for="feedback-email">{{ t('widget.emailLabel') }}</FieldLabel>
                            <Input
                                id="feedback-email"
                                type="email"
                                maxlength="254"
                                autocomplete="email"
                                :placeholder="t('widget.emailPlaceholder')"
                                :model-value="email"
                                :aria-invalid="Boolean(emailError)"
                                @update:model-value="email = String($event)"
                            />
                            <FieldError v-if="emailError">{{ emailError }}</FieldError>
                        </Field>
                    </FieldGroup>
                    <Alert v-if="requestError" variant="destructive">
                        <AlertTitle>{{ t('widget.submitFailed') }}</AlertTitle>
                        <AlertDescription>{{ requestError }}</AlertDescription>
                    </Alert>
                    <p v-if="successMessage" role="status" class="text-sm text-muted-foreground">{{ successMessage }}</p>
                    <Button type="submit" :disabled="isSubmitting">
                        {{ isSubmitting ? t('widget.sending') : t('widget.send') }}
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>