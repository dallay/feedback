<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch, type CSSProperties } from 'vue';
import { cn } from 'cn';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import type { FeedbackCategory, ReproductionContext, WidgetAppearance } from '@/types/feedback';
import { normalizeLocale, setLocale, t, translateFieldError } from '@/widget/i18n';
import { createWidgetAppearanceMessage, panelThemeStyles, resolveWidgetAppearance } from '@/widget/appearance';
import { isFeedbackCategory } from '@/widget/category';
import { resolveFeedbackResponseErrors } from '@/widget/response-error';
import {
    extractClipboardImage,
    formatFileSize,
    validateScreenshotFile,
    type AllowedScreenshotMime,
} from '@/widget/screenshot';
import { verifyWidgetVisitor } from '@/widget/turnstile';
import { registerTools, type ToolRegistration, type WebMCPTool } from '@/webmcp/register-tools';

const props = withDefaults(
    defineProps<{
        projectId: number;
        allowedOrigins: string[];
        appearance: WidgetAppearance;
        turnstileSiteKey?: string | null;
        attachmentsEnabled?: boolean;
    }>(),
    {
        attachmentsEnabled: false,
    },
);

const attachmentsEnabled = computed(() => props.attachmentsEnabled === true);

const widgetLocale = normalizeLocale(
    typeof window === 'undefined' ? null : new URLSearchParams(window.location.search).get('locale'),
);
setLocale(widgetLocale, false);

const MAX_MESSAGE_LENGTH = 2000;
const numberFormatter = new Intl.NumberFormat(widgetLocale, { useGrouping: 'always' });

const resolvedAppearance = computed(() => resolveWidgetAppearance(props.appearance));
const themeStyles = computed(() => panelThemeStyles(resolvedAppearance.value));
const panelStyle = computed<CSSProperties>(() => ({
    ...themeStyles.value,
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

const appliedRootTokens = new Set<string>();

function applyRootThemeStyles(styles: Record<string, string | undefined>): void {
    if (typeof document === 'undefined') {
        return;
    }

    const rootStyle = document.documentElement.style;
    for (const token of appliedRootTokens) {
        if (!(token in styles) || styles[token] === undefined) {
            rootStyle.removeProperty(token);
            appliedRootTokens.delete(token);
        }
    }

    for (const [token, value] of Object.entries(styles)) {
        if (value !== undefined) {
            rootStyle.setProperty(token, value);
            appliedRootTokens.add(token);
        }
    }
}

watch(themeStyles, (styles) => applyRootThemeStyles(styles), { immediate: true });

const panelDialog = ref<HTMLDialogElement | null>(null);
const panelTitle = ref<HTMLHeadingElement | null>(null);
const confirmationStatus = ref<HTMLElement | null>(null);
const turnstileContainer = ref<HTMLElement | null>(null);
const screenshotInput = ref<HTMLInputElement | null>(null);
const parentOrigin = ref<string | null>(null);
const roomyComposer = ref(false);
const message = ref('');
const email = ref('');
const replyConsent = ref(false);
const selectedCategory = ref<FeedbackCategory | ''>('');
const includeReproductionContext = ref(false);
const reproductionContext = shallowRef<ReproductionContext | null>(null);
const isLoadingReproductionContext = ref(false);
const selectedScreenshot = shallowRef<{ file: File; mimeType: AllowedScreenshotMime } | null>(null);
const screenshotPreviewUrl = ref<string | null>(null);
const screenshotError = ref('');
const messageError = ref('');
const emailError = ref('');
const categoryError = ref('');
const requestError = ref('');
const successMessage = ref('');
const isSubmitted = ref(false);
const isSubmitting = ref(false);
const messageCharacterCount = computed(
    () =>
        `${numberFormatter.format(message.value.length)} / ${numberFormatter.format(MAX_MESSAGE_LENGTH)} ${t('widget.characters')}`,
);
let responseTimeout: ReturnType<typeof setTimeout> | undefined;
let reproductionContextTimeout: ReturnType<typeof setTimeout> | undefined;
let webMcpRegistration: ToolRegistration | undefined;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null;
}

function hasControlCharacter(value: string): boolean {
    return [...value].some((character) => {
        const code = character.codePointAt(0);
        return code !== undefined && (code < 0x20 || code === 0x7f);
    });
}

function isReproductionContext(value: unknown): value is ReproductionContext {
    if (!isRecord(value) || Array.isArray(value)) {
        return false;
    }

    const keys = Object.keys(value);
    if (keys.length !== 3 || !['page_path', 'app_version', 'viewport'].every((key) => keys.includes(key))) {
        return false;
    }

    const pagePath = value.page_path;
    const safePagePath =
        pagePath === null ||
        (typeof pagePath === 'string' &&
            pagePath.length <= 512 &&
            pagePath.startsWith('/') &&
            !pagePath.startsWith('//') &&
            !/[?#\\%]/.test(pagePath) &&
            !hasControlCharacter(pagePath) &&
            (pagePath === '/' ||
                (pagePath.endsWith('/') ? pagePath.slice(1, -1) : pagePath.slice(1))
                    .split('/')
                    .every((segment) => /^[A-Za-z_-]+$/.test(segment) || /^:[A-Za-z]\w*$/.test(segment))));
    const appVersion = value.app_version;
    const safeAppVersion =
        appVersion === null ||
        (typeof appVersion === 'string' && /^[A-Za-z0-9][A-Za-z0-9._+-]{0,63}$/.test(appVersion));
    const viewport = value.viewport;
    const safeViewport =
        viewport === null ||
        (isRecord(viewport) &&
            !Array.isArray(viewport) &&
            Object.keys(viewport).length === 2 &&
            Number.isInteger(viewport.width) &&
            Number.isInteger(viewport.height) &&
            Number(viewport.width) >= 100 &&
            Number(viewport.width) <= 10_000 &&
            Number(viewport.width) % 100 === 0 &&
            Number(viewport.height) >= 100 &&
            Number(viewport.height) <= 10_000 &&
            Number(viewport.height) % 100 === 0);

    return (
        safePagePath &&
        safeAppVersion &&
        safeViewport &&
        (pagePath !== null || appVersion !== null || viewport !== null)
    );
}

function clearReproductionContextTimeout(): void {
    if (reproductionContextTimeout) {
        clearTimeout(reproductionContextTimeout);
        reproductionContextTimeout = undefined;
    }
}

function resetReproductionContext(): void {
    clearReproductionContextTimeout();
    includeReproductionContext.value = false;
    reproductionContext.value = null;
    isLoadingReproductionContext.value = false;
}

function revokeScreenshotPreview(): void {
    if (screenshotPreviewUrl.value) {
        URL.revokeObjectURL(screenshotPreviewUrl.value);
        screenshotPreviewUrl.value = null;
    }
}

function clearScreenshot(): void {
    revokeScreenshotPreview();
    selectedScreenshot.value = null;
    screenshotError.value = '';
    if (screenshotInput.value) {
        screenshotInput.value.value = '';
    }
}

function selectScreenshotFile(file: File): void {
    const validation = validateScreenshotFile(file);
    if (!validation.ok) {
        revokeScreenshotPreview();
        selectedScreenshot.value = null;
        if (screenshotInput.value) {
            screenshotInput.value.value = '';
        }
        screenshotError.value =
            validation.error === 'tooLarge' ? t('widget.screenshotTooLarge') : t('widget.screenshotInvalidType');
        return;
    }

    revokeScreenshotPreview();
    selectedScreenshot.value = { file, mimeType: validation.mimeType };
    screenshotPreviewUrl.value = URL.createObjectURL(file);
    screenshotError.value = '';
}

function handleScreenshotChange(event: Event): void {
    const target = event.currentTarget;
    if (!(target instanceof HTMLInputElement)) {
        return;
    }

    const file = target.files?.[0];
    if (!file) {
        clearScreenshot();
        return;
    }

    selectScreenshotFile(file);
}

function handlePaste(event: ClipboardEvent): void {
    if (!attachmentsEnabled.value || selectedCategory.value !== 'bug' || isSubmitting.value) {
        return;
    }

    const file = extractClipboardImage(event.clipboardData);
    if (!file) {
        return;
    }

    event.preventDefault();
    selectScreenshotFile(file);
}

async function openPanel(): Promise<void> {
    const dialog = panelDialog.value;
    if (!dialog) {
        return;
    }

    if (typeof dialog.showPopover === 'function') {
        if (!dialog.matches(':popover-open')) {
            dialog.showPopover();
        }
    } else if (!dialog.open) {
        dialog.show();
    }

    await nextTick();
    if (panelTitle.value) {
        panelTitle.value.focus();
    } else {
        dialog
            .querySelector<HTMLElement>('button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])')
            ?.focus();
    }
}

function firstInvalidFieldId(): string | null {
    if (categoryError.value) {
        return 'feedback-category';
    }
    if (messageError.value) {
        return 'feedback-message';
    }
    if (screenshotError.value) {
        return 'feedback-screenshot';
    }
    if (emailError.value) {
        return 'feedback-email';
    }
    return null;
}

async function focusFirstInvalidField(): Promise<void> {
    await nextTick();
    const targetId = firstInvalidFieldId();
    if (!targetId) {
        return;
    }

    panelDialog.value?.querySelector<HTMLElement>(`#${targetId}`)?.focus();
}

function isValidClientEmail(value: string): boolean {
    const input = panelDialog.value?.querySelector<HTMLInputElement>('#feedback-email');
    if (input && input.value.trim() === value) {
        return !input.validity.typeMismatch;
    }

    const probe = document.createElement('input');
    probe.type = 'email';
    probe.value = value;
    return probe.validity.valid;
}

function closePanelFromParent(): void {
    const dialog = panelDialog.value;
    if (!dialog) {
        return;
    }

    if (typeof dialog.hidePopover === 'function' && dialog.matches(':popover-open')) {
        dialog.hidePopover();
    } else if (dialog.open) {
        dialog.close();
    }
}

function requestPanelClose(): void {
    const dialog = panelDialog.value;
    if (dialog && typeof dialog.hidePopover === 'function' && dialog.matches(':popover-open')) {
        dialog.hidePopover();
        return;
    }

    if (dialog?.open) {
        dialog.close();
    }
    notifyParentOfClose();
}

function handlePanelToggle(event: Event): void {
    if ((event as ToggleEvent).newState === 'closed') {
        notifyParentOfClose();
    }
}

function handlePanelKeydown(event: KeyboardEvent): void {
    const dialog = panelDialog.value;
    const isSelectEvent = event.composedPath().some((target) => {
        return target instanceof Element && target.matches('[data-slot="select-content"]');
    });

    if (event.key !== 'Escape' || isSelectEvent || !dialog || (!dialog.open && !dialog.matches(':popover-open'))) {
        return;
    }

    event.preventDefault();
    requestPanelClose();
}

function notifyParentOfClose(): void {
    if (parentOrigin.value) {
        window.parent.postMessage({ type: 'feedback:close' }, parentOrigin.value);
    }
}

function updateCategory(value: unknown): void {
    if (!isFeedbackCategory(value)) {
        return;
    }

    selectedCategory.value = value;
    categoryError.value = '';
    if (value !== 'bug') {
        resetReproductionContext();
        clearScreenshot();
    }
}

function fillFeedbackForm(input: unknown): string {
    if (!isRecord(input) || Array.isArray(input)) {
        return 'Input must be an object with category, message, and optional email.';
    }

    if (Object.keys(input).some((key) => !['category', 'message', 'email'].includes(key))) {
        return 'Only category, message, and email are supported.';
    }

    if (!isFeedbackCategory(input.category)) {
        categoryError.value = t('error.feedbackCategory');
        return 'Invalid category. Choose bug, feature, question, or praise.';
    }

    if (typeof input.message !== 'string' || !input.message.trim()) {
        messageError.value = t('widget.messageRequired');
        return 'Message is required.';
    }

    if (input.message.length > 2000) {
        messageError.value = t('widget.messageTooLong');
        return 'Message must contain no more than 2,000 characters.';
    }

    if (Object.hasOwn(input, 'email') && typeof input.email !== 'string') {
        emailError.value = translateFieldError('feedbackEmail');
        return 'Email must be a string.';
    }

    if (typeof input.email === 'string' && input.email.length > 254) {
        emailError.value = t('widget.emailTooLong');
        return 'Email must contain no more than 254 characters.';
    }

    if (isSubmitting.value) {
        return 'The form cannot be filled while feedback is being submitted.';
    }

    selectedCategory.value = input.category;
    if (input.category !== 'bug') {
        clearScreenshot();
    }
    message.value = input.message;
    if (typeof input.email === 'string') {
        email.value = input.email;
    }
    messageError.value = '';
    emailError.value = '';
    categoryError.value = '';
    requestError.value = '';
    successMessage.value = '';
    isSubmitted.value = false;

    return 'Form filled. Feedback was not submitted.';
}

const fillFeedbackFormTool: WebMCPTool<unknown> = {
    name: 'fill_feedback_form',
    description:
        'Fill the feedback category, message, and optional email. This does not submit feedback or change consent or reproduction context.',
    inputSchema: {
        type: 'object',
        properties: {
            category: {
                type: 'string',
                enum: ['bug', 'feature', 'question', 'praise'],
                description: 'The feedback category.',
            },
            message: {
                type: 'string',
                minLength: 1,
                maxLength: 2000,
                description: 'The feedback message.',
            },
            email: {
                type: 'string',
                maxLength: 254,
                description: 'Optional email address.',
            },
        },
        required: ['category', 'message'],
        additionalProperties: false,
    },
    execute: fillFeedbackForm,
};

function handleParentMessage(event: MessageEvent<unknown>): void {
    if (event.source !== window.parent || !props.allowedOrigins.includes(event.origin) || !isRecord(event.data)) {
        return;
    }

    if (event.data.type === 'feedback:init') {
        parentOrigin.value = event.origin;
        roomyComposer.value = event.data.composer === 'roomy';
        window.parent.postMessage(createWidgetAppearanceMessage(props.appearance), event.origin);
        return;
    }

    if (event.origin !== parentOrigin.value) {
        return;
    }

    handleAuthenticatedParentMessage(event.data);
}

function handleAuthenticatedParentMessage(data: Record<string, unknown>): void {
    switch (data.type) {
        case 'feedback:open':
            void openPanel();
            return;
        case 'feedback:close':
            closePanelFromParent();
            return;
        case 'feedback:context':
            updateReproductionContext(data);
            return;
        case 'feedback:response':
            if (typeof data.ok === 'boolean') {
                handleFeedbackResponse(data, data.ok);
            }
            return;
        default:
            return;
    }
}

function updateReproductionContext(data: Record<string, unknown>): void {
    clearReproductionContextTimeout();
    isLoadingReproductionContext.value = false;
    if (includeReproductionContext.value && selectedCategory.value === 'bug') {
        reproductionContext.value = isReproductionContext(data.context) ? data.context : null;
    }
}

function resetToForm(): void {
    isSubmitted.value = false;
    successMessage.value = '';
    messageError.value = '';
    emailError.value = '';
    categoryError.value = '';
    screenshotError.value = '';
    requestError.value = '';
}

function handleFeedbackResponse(data: Record<string, unknown>, ok: boolean): void {
    if (responseTimeout) {
        clearTimeout(responseTimeout);
    }

    isSubmitting.value = false;

    if (ok) {
        isSubmitted.value = true;
        successMessage.value = t('widget.success');
        messageError.value = '';
        emailError.value = '';
        categoryError.value = '';
        requestError.value = '';
        message.value = '';
        email.value = '';
        replyConsent.value = false;
        selectedCategory.value = '';
        resetReproductionContext();
        clearScreenshot();
        void nextTick(() => {
            confirmationStatus.value?.focus();
        });
        return;
    }

    const errors = resolveFeedbackResponseErrors(data, widgetLocale);
    messageError.value = errors.messageError;
    emailError.value = errors.emailError;
    categoryError.value = errors.categoryError;
    screenshotError.value = errors.screenshotError;
    requestError.value = errors.requestError;
    if (categoryError.value || messageError.value || screenshotError.value || emailError.value) {
        void focusFirstInvalidField();
    }
}

function toggleReproductionContext(event: Event): void {
    const target = event.currentTarget;
    if (!(target instanceof HTMLInputElement)) {
        return;
    }

    clearReproductionContextTimeout();
    includeReproductionContext.value = target.checked;
    reproductionContext.value = null;
    isLoadingReproductionContext.value = target.checked;
    if (!target.checked) {
        return;
    }

    const targetOrigin = parentOrigin.value;
    if (!targetOrigin || !props.allowedOrigins.includes(targetOrigin)) {
        isLoadingReproductionContext.value = false;
        return;
    }

    window.parent.postMessage({ type: 'feedback:context-request' }, targetOrigin);
    reproductionContextTimeout = setTimeout(() => {
        isLoadingReproductionContext.value = false;
    }, 5000);
}

async function validateSubmission(
    targetOrigin: string | null,
): Promise<{ ok: true; targetOrigin: string; trimmedEmail: string } | { ok: false }> {
    if (!targetOrigin || !props.allowedOrigins.includes(targetOrigin)) {
        requestError.value = t('widget.openAllowed');
        return { ok: false };
    }

    categoryError.value = '';
    messageError.value = '';
    emailError.value = '';

    if (!isFeedbackCategory(selectedCategory.value)) {
        categoryError.value = t('error.feedbackCategory');
        await focusFirstInvalidField();
        return { ok: false };
    }

    if (!message.value.trim()) {
        messageError.value = t('widget.messageRequired');
        await focusFirstInvalidField();
        return { ok: false };
    }

    if (message.value.length > 2000) {
        messageError.value = t('widget.messageTooLong');
        await focusFirstInvalidField();
        return { ok: false };
    }

    const trimmedEmail = email.value.trim();

    if (email.value.length > 254) {
        emailError.value = t('widget.emailTooLong');
        await focusFirstInvalidField();
        return { ok: false };
    }

    if (replyConsent.value && !trimmedEmail) {
        emailError.value = t('widget.replyEmailRequired');
        await focusFirstInvalidField();
        return { ok: false };
    }

    if (trimmedEmail && !isValidClientEmail(trimmedEmail)) {
        emailError.value = t('error.feedbackEmail');
        await focusFirstInvalidField();
        return { ok: false };
    }

    return { ok: true, targetOrigin, trimmedEmail };
}

async function resolveTurnstileToken(): Promise<{ ok: true; token?: string } | { ok: false }> {
    if (!props.turnstileSiteKey) {
        return { ok: true };
    }

    try {
        if (!turnstileContainer.value) {
            throw new Error('Verification unavailable.');
        }
        const token = await verifyWidgetVisitor(turnstileContainer.value, props.turnstileSiteKey, widgetLocale);
        return { ok: true, token };
    } catch {
        requestError.value = t('widget.verificationFailed');
        return { ok: false };
    }
}

async function prepareScreenshotPayload(selection: { file: File; mimeType: AllowedScreenshotMime } | null): Promise<
    | {
          ok: true;
          payload?: { name: string; type: AllowedScreenshotMime; bytes: Uint8Array };
          transferables: Transferable[];
      }
    | { ok: false }
> {
    if (!selection) {
        return { ok: true, transferables: [] };
    }

    try {
        const buffer = await selection.file.arrayBuffer();
        return {
            ok: true,
            payload: {
                name: selection.file.name || 'screenshot',
                type: selection.mimeType,
                bytes: new Uint8Array(buffer),
            },
            transferables: [buffer],
        };
    } catch {
        screenshotError.value = t('widget.screenshotServerInvalid');
        return { ok: false };
    }
}

async function submit(): Promise<void> {
    if (isSubmitting.value) {
        return;
    }
    const validated = await validateSubmission(parentOrigin.value);
    if (!validated.ok) {
        return;
    }
    const { targetOrigin, trimmedEmail } = validated;

    isSubmitting.value = true;
    messageError.value = '';
    emailError.value = '';
    categoryError.value = '';
    screenshotError.value = '';
    requestError.value = '';
    successMessage.value = '';

    // Capture the validated values before an interactive challenge can yield to further edits.
    const submission = {
        message: message.value,
        email: trimmedEmail || undefined,
        category: selectedCategory.value,
        replyConsent: replyConsent.value,
        reproductionContext: includeReproductionContext.value ? (reproductionContext.value ?? undefined) : undefined,
    };
    const screenshotSelection =
        attachmentsEnabled.value && selectedCategory.value === 'bug' ? selectedScreenshot.value : null;

    const turnstileResult = await resolveTurnstileToken();
    if (!turnstileResult.ok) {
        isSubmitting.value = false;
        return;
    }

    const screenshotResult = await prepareScreenshotPayload(screenshotSelection);
    if (!screenshotResult.ok) {
        isSubmitting.value = false;
        return;
    }

    const messagePayload = {
        type: 'feedback:submit',
        ...submission,
        screenshot: screenshotResult.payload,
        turnstileToken: turnstileResult.token,
    };

    if (screenshotResult.transferables.length > 0) {
        window.parent.postMessage(messagePayload, targetOrigin, screenshotResult.transferables);
    } else {
        window.parent.postMessage(messagePayload, targetOrigin);
    }

    responseTimeout = setTimeout(() => {
        isSubmitting.value = false;
        requestError.value = t('widget.timedOut');
    }, 15000);
}

onMounted(() => {
    webMcpRegistration = registerTools([fillFeedbackFormTool], { exposedTo: props.allowedOrigins });
    window.addEventListener('message', handleParentMessage);
    document.addEventListener('keydown', handlePanelKeydown);

    for (const origin of props.allowedOrigins) {
        window.parent.postMessage({ type: 'feedback:ready' }, origin);
    }
});
onUnmounted(() => {
    webMcpRegistration?.dispose();
    window.removeEventListener('message', handleParentMessage);
    document.removeEventListener('keydown', handlePanelKeydown);
    applyRootThemeStyles({});
    if (responseTimeout) {
        clearTimeout(responseTimeout);
    }
    clearReproductionContextTimeout();
    revokeScreenshotPreview();
});
</script>

<template>
    <dialog
        ref="panelDialog"
        popover="manual"
        aria-labelledby="feedback-widget-title"
        class="m-0 h-full w-full max-h-none max-w-none overflow-y-auto border-0 bg-transparent p-0 text-foreground"
        @toggle="handlePanelToggle"
    >
        <main class="min-h-full bg-background p-4 text-foreground" :style="panelStyle">
            <Card class="mx-auto w-full max-w-lg" :style="panelStyle">
                <CardHeader class="flex flex-row items-start justify-between gap-3 space-y-0">
                    <div class="grid min-w-0 gap-1.5">
                        <h1
                            id="feedback-widget-title"
                            ref="panelTitle"
                            tabindex="-1"
                            class="text-base leading-snug font-medium cn-font-heading focus:outline-none"
                        >
                            {{ t('widget.title') }}
                        </h1>
                        <CardDescription>{{ t('widget.description') }}</CardDescription>
                    </div>
                    <Button type="button" variant="ghost" size="sm" class="shrink-0" @click="requestPanelClose">
                        {{ t('widget.close') }}
                    </Button>
                </CardHeader>
                <CardContent class="flex flex-col gap-4">
                    <output v-if="!parentOrigin" aria-live="polite" class="text-sm text-muted-foreground">
                        {{ t('widget.openAllowed') }}
                    </output>
                    <section v-else-if="isSubmitted" class="flex flex-col gap-4 py-2">
                        <div class="flex flex-col gap-1.5">
                            <output
                                ref="confirmationStatus"
                                role="status"
                                aria-live="polite"
                                tabindex="-1"
                                class="text-base font-medium leading-snug focus:outline-none"
                            >
                                {{ successMessage }}
                            </output>
                            <p class="text-sm text-muted-foreground">
                                {{ t('widget.confirmationDescription') }}
                            </p>
                        </div>
                        <div class="flex flex-wrap gap-2">
                            <Button type="button" :style="accentStyle" @click="resetToForm">
                                {{ t('widget.sendAnother') }}
                            </Button>
                            <Button type="button" variant="outline" @click="requestPanelClose">
                                {{ t('widget.closePanel') }}
                            </Button>
                        </div>
                    </section>
                    <form v-else novalidate class="flex flex-col gap-5" @submit.prevent="submit" @paste="handlePaste">
                        <FieldGroup>
                            <Field :data-invalid="categoryError ? 'true' : undefined">
                                <FieldLabel for="feedback-category">{{ t('widget.categoryLabel') }}</FieldLabel>
                                <Select :model-value="selectedCategory" @update:model-value="updateCategory">
                                    <SelectTrigger
                                        id="feedback-category"
                                        :aria-invalid="Boolean(categoryError)"
                                        :aria-describedby="categoryError ? 'feedback-category-error' : undefined"
                                        class="w-full"
                                    >
                                        <SelectValue :placeholder="t('widget.categoryPlaceholder')" />
                                    </SelectTrigger>
                                    <SelectContent :to="panelDialog ?? undefined">
                                        <SelectGroup>
                                            <SelectItem value="bug">{{ t('category.bug') }}</SelectItem>
                                            <SelectItem value="feature">{{ t('category.feature') }}</SelectItem>
                                            <SelectItem value="question">{{ t('category.question') }}</SelectItem>
                                            <SelectItem value="praise">{{ t('category.praise') }}</SelectItem>
                                        </SelectGroup>
                                    </SelectContent>
                                </Select>
                                <FieldError v-if="categoryError" id="feedback-category-error">
                                    {{ categoryError }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="messageError ? 'true' : undefined">
                                <div class="flex items-baseline justify-between gap-2">
                                    <FieldLabel for="feedback-message">{{ t('widget.messageLabel') }}</FieldLabel>
                                    <span
                                        id="feedback-message-counter"
                                        class="text-xs tabular-nums text-muted-foreground"
                                    >
                                        {{ messageCharacterCount }}
                                    </span>
                                </div>
                                <Textarea
                                    id="feedback-message"
                                    :class="cn(roomyComposer && 'min-h-[clamp(6rem,22dvh,9rem)]')"
                                    required
                                    maxlength="2000"
                                    rows="5"
                                    :placeholder="t('widget.messagePlaceholder')"
                                    :model-value="message"
                                    :aria-invalid="Boolean(messageError)"
                                    :aria-describedby="
                                        messageError
                                            ? 'feedback-message-error feedback-message-counter'
                                            : 'feedback-message-counter'
                                    "
                                    @update:model-value="message = String($event)"
                                />
                                <FieldError v-if="messageError" id="feedback-message-error">
                                    {{ messageError }}
                                </FieldError>
                            </Field>
                            <Field v-if="selectedCategory === 'bug' && attachmentsEnabled">
                                <label
                                    for="feedback-screenshot"
                                    class="flex w-fit items-center gap-2 text-sm leading-snug font-medium select-none"
                                >
                                    {{ t('widget.screenshotLabel') }}
                                </label>
                                <p id="feedback-screenshot-description" class="text-sm text-muted-foreground">
                                    {{ t('widget.screenshotDescription') }}
                                </p>
                                <input
                                    id="feedback-screenshot"
                                    ref="screenshotInput"
                                    type="file"
                                    accept="image/png,image/jpeg,image/webp"
                                    :disabled="isSubmitting"
                                    :aria-invalid="Boolean(screenshotError)"
                                    :aria-describedby="
                                        screenshotError
                                            ? 'feedback-screenshot-error feedback-screenshot-description feedback-screenshot-paste-hint'
                                            : 'feedback-screenshot-description feedback-screenshot-paste-hint'
                                    "
                                    class="block w-full text-sm file:mr-3 file:rounded-md file:border file:border-input file:bg-background file:px-3 file:py-1.5 file:text-sm file:font-medium hover:file:bg-accent"
                                    @change="handleScreenshotChange"
                                />
                                <p id="feedback-screenshot-paste-hint" class="text-xs text-muted-foreground">
                                    {{ t('widget.screenshotPasteHint') }}
                                </p>
                                <div
                                    v-if="selectedScreenshot && screenshotPreviewUrl"
                                    class="mt-2 flex flex-col gap-2 rounded-md border p-3"
                                >
                                    <img
                                        :src="screenshotPreviewUrl"
                                        :alt="t('widget.screenshotPreviewAlt')"
                                        class="max-h-40 w-full rounded border bg-muted/30 object-contain"
                                    />
                                    <div class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
                                        <span class="truncate">
                                            {{ selectedScreenshot.file.name || 'screenshot' }} ·
                                            {{ formatFileSize(selectedScreenshot.file.size) }}
                                        </span>
                                        <Button
                                            type="button"
                                            variant="outline"
                                            size="sm"
                                            class="shrink-0"
                                            :disabled="isSubmitting"
                                            @click="clearScreenshot"
                                        >
                                            {{ t('widget.screenshotRemove') }}
                                        </Button>
                                    </div>
                                </div>
                                <FieldError v-if="screenshotError" id="feedback-screenshot-error">
                                    {{ screenshotError }}
                                </FieldError>
                            </Field>
                            <Field v-if="selectedCategory === 'bug'">
                                <div class="flex items-start gap-3">
                                    <input
                                        id="feedback-reproduction-context"
                                        type="checkbox"
                                        class="mt-1 size-4 shrink-0 accent-primary"
                                        :checked="includeReproductionContext"
                                        :disabled="isSubmitting"
                                        aria-describedby="feedback-reproduction-context-description"
                                        @change="toggleReproductionContext"
                                    />
                                    <div class="flex flex-col gap-1">
                                        <label
                                            for="feedback-reproduction-context"
                                            class="w-fit text-sm font-normal leading-snug"
                                        >
                                            {{ t('widget.contextInclude') }}
                                        </label>
                                        <p
                                            id="feedback-reproduction-context-description"
                                            class="text-sm text-muted-foreground"
                                        >
                                            {{ t('widget.contextDescription') }}
                                        </p>
                                    </div>
                                </div>
                                <div v-if="includeReproductionContext" class="mt-3 rounded-md border p-3 text-sm">
                                    <output v-if="isLoadingReproductionContext" aria-live="polite">
                                        {{ t('widget.contextLoading') }}
                                    </output>
                                    <output v-else-if="!reproductionContext" aria-live="polite">
                                        {{ t('widget.contextUnavailable') }}
                                    </output>
                                    <section v-else :aria-label="t('widget.contextPreview')" class="min-w-0">
                                        <dl class="grid gap-2">
                                            <div>
                                                <dt class="font-medium">{{ t('widget.contextPagePath') }}</dt>
                                                <dd v-if="reproductionContext.page_path" class="break-all">
                                                    {{ reproductionContext.page_path }}
                                                </dd>
                                                <dd v-else>{{ t('widget.contextPathOmitted') }}</dd>
                                            </div>
                                            <div v-if="reproductionContext.app_version">
                                                <dt class="font-medium">{{ t('widget.contextAppVersion') }}</dt>
                                                <dd class="break-all">{{ reproductionContext.app_version }}</dd>
                                            </div>
                                            <div v-if="reproductionContext.viewport">
                                                <dt class="font-medium">{{ t('widget.contextViewport') }}</dt>
                                                <dd>
                                                    {{ reproductionContext.viewport.width }} ×
                                                    {{ reproductionContext.viewport.height }} px
                                                </dd>
                                            </div>
                                        </dl>
                                    </section>
                                </div>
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
                                    :aria-describedby="emailError ? 'feedback-email-error' : undefined"
                                    @update:model-value="email = String($event)"
                                />
                                <FieldError v-if="emailError" id="feedback-email-error">{{ emailError }}</FieldError>
                            </Field>
                            <Field>
                                <div class="flex items-start gap-3">
                                    <input
                                        id="feedback-reply-consent"
                                        v-model="replyConsent"
                                        type="checkbox"
                                        class="mt-1 size-4 shrink-0 accent-primary"
                                        aria-describedby="feedback-reply-consent-description"
                                    />
                                    <div class="flex flex-col gap-1">
                                        <label
                                            for="feedback-reply-consent"
                                            class="w-fit text-sm font-normal leading-snug"
                                        >
                                            {{ t('widget.replyConsent') }}
                                        </label>
                                        <p
                                            id="feedback-reply-consent-description"
                                            class="text-sm text-muted-foreground"
                                        >
                                            {{ t('widget.replyConsentDescription') }}
                                        </p>
                                    </div>
                                </div>
                            </Field>
                        </FieldGroup>
                        <div v-if="turnstileSiteKey" ref="turnstileContainer" class="empty:hidden" />
                        <Alert v-if="requestError" variant="destructive">
                            <AlertTitle>{{ t('widget.submitFailed') }}</AlertTitle>
                            <AlertDescription>{{ requestError }}</AlertDescription>
                        </Alert>
                        <Button
                            type="submit"
                            :disabled="isSubmitting || (includeReproductionContext && !reproductionContext)"
                            :style="accentStyle"
                        >
                            {{ isSubmitting ? t('widget.sending') : t('widget.send') }}
                        </Button>
                    </form>
                </CardContent>
            </Card>
        </main>
    </dialog>
</template>
