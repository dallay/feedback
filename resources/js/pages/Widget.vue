<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, type CSSProperties } from 'vue';
import { Head } from '@inertiajs/vue3';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import type { FeedbackCategory, WidgetAppearance } from '@/types/feedback';
import { normalizeLocale, setLocale, t, translateFieldError } from '@/i18n';
import { createWidgetAppearanceMessage, panelThemeStyles, resolveWidgetAppearance } from '@/widget/appearance';
import { isFeedbackCategory } from '@/widget/category';

const props = defineProps<{
    projectId: number;
    allowedOrigins: string[];
    appearance: WidgetAppearance;
}>();

const widgetLocale = normalizeLocale(
    typeof window === 'undefined' ? null : new URLSearchParams(window.location.search).get('locale'),
);
setLocale(widgetLocale, false);

const resolvedAppearance = computed(() => resolveWidgetAppearance(props.appearance));
const panelStyle = computed<CSSProperties>(() => ({
    ...panelThemeStyles(resolvedAppearance.value),
    '--feedback-panel-background': resolvedAppearance.value.panel_background_color,
    '--feedback-panel-text': resolvedAppearance.value.panel_text_color,
    '--feedback-panel-accent': resolvedAppearance.value.panel_accent_color,
    backgroundColor: 'var(--feedback-panel-background)',
    color: 'var(--feedback-panel-text)',
}));
const accentStyle: CSSProperties = {
    backgroundColor: 'var(--feedback-panel-accent)',
    borderColor: 'var(--feedback-panel-accent)',
};

const parentOrigin = ref<string | null>(null);
const message = ref('');
const email = ref('');
const replyConsent = ref(false);
const selectedCategory = ref<FeedbackCategory | ''>('');
const messageError = ref('');
const emailError = ref('');
const categoryError = ref('');
const requestError = ref('');
const successMessage = ref('');
const isSubmitting = ref(false);
let responseTimeout: ReturnType<typeof setTimeout> | undefined;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null;
}

function hasFieldError(payload: Record<string, unknown>, field: 'message' | 'email' | 'category'): boolean {
    if (!isRecord(payload.errors) || !Array.isArray(payload.errors[field])) {
        return false;
    }

    const [error] = payload.errors[field];
    return typeof error === 'string';
}

function updateCategory(value: unknown): void {
    if (!isFeedbackCategory(value)) {
        return;
    }

    selectedCategory.value = value;
    categoryError.value = '';
}

function handleParentMessage(event: MessageEvent<unknown>): void {
    if (event.source !== window.parent || !props.allowedOrigins.includes(event.origin) || !isRecord(event.data)) {
        return;
    }

    if (event.data.type === 'feedback:init') {
        parentOrigin.value = event.origin;
        window.parent.postMessage(createWidgetAppearanceMessage(props.appearance), event.origin);
        return;
    }

    if (
        event.origin !== parentOrigin.value ||
        event.data.type !== 'feedback:response' ||
        typeof event.data.ok !== 'boolean'
    ) {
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
        categoryError.value = '';
        requestError.value = '';
        message.value = '';
        email.value = '';
        replyConsent.value = false;
        selectedCategory.value = '';
        return;
    }

    messageError.value = hasFieldError(event.data, 'message') ? translateFieldError('feedbackMessage') : '';
    emailError.value = hasFieldError(event.data, 'email') ? translateFieldError('feedbackEmail') : '';
    categoryError.value = hasFieldError(event.data, 'category') ? translateFieldError('feedbackCategory') : '';
    requestError.value = messageError.value || emailError.value || categoryError.value ? '' : t('widget.requestFailed');
}

function submit(): void {
    const targetOrigin = parentOrigin.value;

    if (!targetOrigin || !props.allowedOrigins.includes(targetOrigin)) {
        requestError.value = t('widget.openAllowed');
        return;
    }

    if (!isFeedbackCategory(selectedCategory.value)) {
        categoryError.value = t('error.feedbackCategory');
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

    if (replyConsent.value && !email.value.trim()) {
        emailError.value = t('widget.replyEmailRequired');
        return;
    }

    isSubmitting.value = true;
    messageError.value = '';
    emailError.value = '';
    categoryError.value = '';
    requestError.value = '';
    successMessage.value = '';

    window.parent.postMessage(
        {
            type: 'feedback:submit',
            message: message.value,
            email: email.value.trim() || undefined,
            category: selectedCategory.value,
            replyConsent: replyConsent.value,
        },
        targetOrigin,
    );

    responseTimeout = setTimeout(() => {
        isSubmitting.value = false;
        requestError.value = t('widget.timedOut');
    }, 15000);
}

onMounted(() => {
    window.addEventListener('message', handleParentMessage);

    for (const origin of props.allowedOrigins) {
        window.parent.postMessage({ type: 'feedback:ready' }, origin);
    }
});
onUnmounted(() => {
    window.removeEventListener('message', handleParentMessage);
    if (responseTimeout) {
        clearTimeout(responseTimeout);
    }
});
</script>

<template>
    <Head :title="t('widget.title')" />
    <main class="min-h-screen bg-background p-4 text-foreground" :style="panelStyle">
        <Card class="mx-auto w-full max-w-lg" :style="panelStyle">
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
                        <Field :data-invalid="categoryError ? 'true' : undefined">
                            <FieldLabel for="feedback-category">{{ t('widget.categoryLabel') }}</FieldLabel>
                            <Select :model-value="selectedCategory" @update:model-value="updateCategory">
                                <SelectTrigger
                                    id="feedback-category"
                                    :aria-invalid="Boolean(categoryError)"
                                    class="w-full"
                                >
                                    <SelectValue :placeholder="t('widget.categoryPlaceholder')" />
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectGroup>
                                        <SelectItem value="bug">{{ t('category.bug') }}</SelectItem>
                                        <SelectItem value="feature">{{ t('category.feature') }}</SelectItem>
                                        <SelectItem value="question">{{ t('category.question') }}</SelectItem>
                                        <SelectItem value="praise">{{ t('category.praise') }}</SelectItem>
                                    </SelectGroup>
                                </SelectContent>
                            </Select>
                            <FieldError v-if="categoryError">{{ categoryError }}</FieldError>
                        </Field>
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
                        <Field>
                            <div class="flex items-start gap-3">
                                <input
                                    id="feedback-reply-consent"
                                    v-model="replyConsent"
                                    type="checkbox"
                                    :aria-label="t('widget.replyConsent')"
                                    class="mt-1 size-4 shrink-0 accent-primary"
                                    aria-describedby="feedback-reply-consent-description"
                                />
                                <div class="flex flex-col gap-1">
                                    <label for="feedback-reply-consent" class="w-fit text-sm font-normal leading-snug">
                                        {{ t('widget.replyConsent') }}
                                    </label>
                                    <p id="feedback-reply-consent-description" class="text-sm text-muted-foreground">
                                        {{ t('widget.replyConsentDescription') }}
                                    </p>
                                </div>
                            </div>
                        </Field>
                    </FieldGroup>
                    <Alert v-if="requestError" variant="destructive">
                        <AlertTitle>{{ t('widget.submitFailed') }}</AlertTitle>
                        <AlertDescription>{{ requestError }}</AlertDescription>
                    </Alert>
                    <p v-if="successMessage" role="status" class="text-sm text-muted-foreground">
                        {{ successMessage }}
                    </p>
                    <Button type="submit" :disabled="isSubmitting" :style="accentStyle">
                        {{ isSubmitting ? t('widget.sending') : t('widget.send') }}
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
