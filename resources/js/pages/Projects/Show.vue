<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { Link, router, useForm, usePage } from '@inertiajs/vue3';
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui';
import AppLayout from '@/layouts/AppLayout.vue';
import ActionConfirmationDialog from '@/components/ActionConfirmationDialog.vue';
import FeedbackList from '@/components/FeedbackList.vue';
import WidgetAppearanceEditor from '@/components/WidgetAppearanceEditor.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import {
    FEEDBACK_CATEGORY_VALUES,
    FEEDBACK_STATUS,
    type FeedbackCategoryFilter,
    type FeedbackFilter,
    type FeedbackMessage,
    type FeedbackPagination,
    type Project,
    type ProjectOrigin,
    type ProjectWebhook,
    type WebhookDelivery,
} from '@/types/feedback';
import { formatDate, t, translateFieldError, type TranslationKey } from '@/i18n';
import { isFeedbackCategoryFilter } from '@/widget/category';
import { projectEmbedSnippet } from './embed-snippet';
import { isProjectTab, projectTabForUrl, projectTabHref } from '@/lib/project-tabs';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const props = defineProps<{
    project: Project;
    origins: ProjectOrigin[];
    hasFeedback: boolean;
    messages: FeedbackMessage[];
    pagination: FeedbackPagination;
    selectedStatus: FeedbackFilter;
    selectedCategory: FeedbackCategoryFilter;
    selectedSearch: string;
    canManageTrackers: boolean;
    canManageWebhooks: boolean;
    webhook: ProjectWebhook | null;
    webhookDeliveries: WebhookDelivery[];
    webhookHistory: Pick<FeedbackPagination, 'previousUrl' | 'nextUrl'> | null;
}>();

const page = usePage();
const tabClass =
    'min-h-11 rounded-md px-1.5 text-xs font-medium sm:px-2.5 sm:text-sm text-muted-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring data-[state=active]:bg-background data-[state=active]:text-foreground data-[state=active]:shadow-sm';
const activeTab = computed(() => projectTabForUrl(page.url, props.canManageWebhooks || props.canManageTrackers));

onMounted(() => {
    // The server does not receive URL fragments; normalize old bookmarks on first load.
    if (window.location.hash === '#project-origins' && !new URLSearchParams(window.location.search).has('tab')) {
        router.replace({
            url: projectTabHref(window.location.href, 'installation'),
            preserveScroll: true,
            preserveState: true,
        });
    }
});

function changeTab(value: unknown): void {
    if (
        !isProjectTab(value) ||
        value === activeTab.value ||
        (value === 'webhooks' && !props.canManageWebhooks) ||
        (value === 'trackers' && !props.canManageTrackers)
    ) {
        return;
    }
    router.get(projectTabHref(page.url, value), {}, { preserveState: true, preserveScroll: true });
}
const webhookSecret = ref<string | null>(null);
watch(
    () => page.flash.webhookSecret,
    (secret) => {
        webhookSecret.value = typeof secret === 'string' ? secret : null;
    },
    { immediate: true },
);

const originForm = useForm({ origin: '' });
const webhookForm = useForm({ endpoint_url: props.webhook?.endpoint_url ?? '' });
const trackerForm = useForm({
    github_repository: props.project.github_repository ?? '',
    linear_workspace: props.project.linear_workspace ?? '',
    linear_team_key: props.project.linear_team_key ?? '',
});
const trackerSaved = ref(false);
watch(
    () => [props.project.github_repository, props.project.linear_workspace, props.project.linear_team_key] as const,
    ([githubRepository, linearWorkspace, linearTeamKey]) => {
        trackerForm.github_repository = githubRepository ?? '';
        trackerForm.linear_workspace = linearWorkspace ?? '';
        trackerForm.linear_team_key = linearTeamKey ?? '';
    },
);
const trackerGithubError = computed(() =>
    trackerForm.errors.github_repository ? translateFieldError('trackerGithubRepository') : '',
);
const trackerLinearWorkspaceError = computed(() => {
    const error = trackerForm.errors.linear_workspace;
    if (!error) {
        return '';
    }
    return error.toLowerCase().includes('team key')
        ? translateFieldError('trackerLinearWorkspaceRequired')
        : translateFieldError('trackerLinearWorkspace');
});
const trackerLinearTeamError = computed(() =>
    trackerForm.errors.linear_team_key ? translateFieldError('trackerLinearTeamKey') : '',
);
const originValue = computed({
    get: () => originForm.origin,
    set: (value: string | number) => {
        originForm.origin = String(value);
    },
});
const originError = computed(() => originForm.errors.origin);
const webhookError = computed(() => webhookForm.errors.endpoint_url);
const originProcessing = computed(() => originForm.processing);
const copyMessageKey = ref<TranslationKey | null>(null);
const statusMessageKey = ref<TranslationKey | null>(null);
const checkingStatus = ref(false);
const retryingWebhookDeliveryId = ref<number | null>(null);
const selectedStatus = ref<FeedbackFilter>(props.selectedStatus);
const selectedCategory = ref<FeedbackCategoryFilter>(props.selectedCategory);
const search = ref(props.selectedSearch);
watch(
    () => [props.selectedStatus, props.selectedCategory, props.selectedSearch] as const,
    ([status, category, selectedSearch]) => {
        selectedStatus.value = status;
        selectedCategory.value = category;
        search.value = selectedSearch;
    },
);
const loaderSnippet = computed(() =>
    projectEmbedSnippet(typeof window === 'undefined' ? '' : window.location.origin, props.project.id),
);

function updateOrigin(value: string | number): void {
    originValue.value = String(value);
}

function addOrigin(): void {
    originForm.post(workspacePath(`/projects/${props.project.id}/origins`), {
        preserveScroll: true,
        onSuccess: () => originForm.reset('origin'),
    });
}

function removeOrigin(originId: number): void {
    router.delete(workspacePath(`/projects/${props.project.id}/origins/${originId}`), { preserveScroll: true });
}

function searchFeedback(): void {
    router.get(
        workspacePath(`/projects/${props.project.id}`),
        {
            status: selectedStatus.value,
            category: selectedCategory.value,
            search: search.value.trim() || undefined,
        },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function filterStatus(value: unknown): void {
    if (!isFeedbackFilter(value) || value === selectedStatus.value) {
        return;
    }

    selectedStatus.value = value;
    router.get(
        workspacePath(`/projects/${props.project.id}`),
        { status: value, category: selectedCategory.value, search: search.value.trim() || undefined },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function filterCategory(value: unknown): void {
    if (!isFeedbackCategoryFilter(value) || value === selectedCategory.value) {
        return;
    }

    selectedCategory.value = value;
    router.get(
        workspacePath(`/projects/${props.project.id}`),
        { status: selectedStatus.value, category: value, search: search.value.trim() || undefined },
        { preserveState: true, preserveScroll: true, replace: true },
    );
}

function isFeedbackFilter(value: unknown): value is FeedbackFilter {
    return (
        value === 'all' ||
        value === FEEDBACK_STATUS.New ||
        value === FEEDBACK_STATUS.InProgress ||
        value === FEEDBACK_STATUS.Resolved
    );
}

async function copySnippet(): Promise<void> {
    try {
        await navigator.clipboard.writeText(loaderSnippet.value);
        copyMessageKey.value = 'projectShow.snippetCopied';
    } catch {
        copyMessageKey.value = 'projectShow.clipboardUnavailable';
    }
}

function saveWebhook(): void {
    webhookForm.post(workspacePath(`/projects/${props.project.id}/webhooks`), { preserveScroll: true });
}

function saveTrackers(): void {
    trackerSaved.value = false;
    trackerForm.patch(workspacePath(`/projects/${props.project.id}/trackers`), {
        preserveScroll: true,
        onSuccess: () => {
            trackerSaved.value = true;
        },
    });
}

function rotateWebhookSecret(): void {
    router.post(workspacePath(`/projects/${props.project.id}/webhooks/rotate-secret`), {}, { preserveScroll: true });
}

function disableWebhook(): void {
    router.delete(workspacePath(`/projects/${props.project.id}/webhooks`), { preserveScroll: true });
}

function retryWebhookDelivery(deliveryId: number): void {
    retryingWebhookDeliveryId.value = deliveryId;
    router.post(
        workspacePath(`/projects/${props.project.id}/webhooks/deliveries/${deliveryId}/retry`),
        {},
        {
            preserveScroll: true,
            onFinish: () => {
                retryingWebhookDeliveryId.value = null;
            },
        },
    );
}

async function copyWebhookSecret(): Promise<void> {
    if (!webhookSecret.value) {
        return;
    }

    try {
        await navigator.clipboard.writeText(webhookSecret.value);
        copyMessageKey.value = 'projectShow.webhookCopySecretSuccess';
    } catch {
        copyMessageKey.value = 'projectShow.webhookCopySecretFailed';
    }
}

function webhookEventLabel(eventType: WebhookDelivery['event_type']): string {
    return t(
        eventType === 'feedback.submitted'
            ? 'projectShow.webhookEventSubmitted'
            : 'projectShow.webhookEventStatusChanged',
    );
}

function webhookStatusLabel(status: WebhookDelivery['delivery_status']): string {
    switch (status) {
        case 'delivered':
            return t('projectShow.webhookStatusDelivered');
        case 'failed':
            return t('projectShow.webhookStatusFailed');
        default:
            return t('projectShow.webhookStatusQueued');
    }
}

function refreshStatus(): void {
    checkingStatus.value = true;
    statusMessageKey.value = null;

    router.reload({
        only: ['origins', 'hasFeedback'],
        onSuccess: () => {
            statusMessageKey.value = 'projectShow.statusRefreshed';
        },
        onError: () => {
            statusMessageKey.value = 'projectShow.statusRefreshFailed';
        },
        onFinish: () => {
            checkingStatus.value = false;
        },
    });
}
</script>

<template>
    <AppLayout :title="props.project.name" :description="t('projectShow.description')">
        <div class="flex flex-col gap-6">
            <Button as-child variant="ghost" class="w-fit px-0">
                <Link :href="workspacePath('/projects')">{{ t('projectShow.back') }}</Link>
            </Button>

            <TabsRoot
                :model-value="activeTab"
                activation-mode="manual"
                class="flex min-w-0 flex-col gap-4"
                :data-project-feedback-available="props.messages.length ? '' : undefined"
                @update:model-value="changeTab"
            >
                <TabsList
                    :aria-label="t('projectShow.tabsLabel')"
                    class="flex w-fit max-w-full flex-wrap gap-1 self-start rounded-lg bg-muted p-1"
                >
                    <TabsTrigger
                        v-for="tab in ['feedback', 'installation', 'appearance'] as const"
                        :key="tab"
                        :value="tab"
                        :class="tabClass"
                        >{{ t(`projectShow.tab.${tab}`) }}</TabsTrigger
                    >
                    <TabsTrigger v-if="props.canManageTrackers" value="trackers" :class="tabClass">{{
                        t('projectShow.tab.trackers')
                    }}</TabsTrigger>
                    <TabsTrigger v-if="props.canManageWebhooks" value="webhooks" :class="tabClass">{{
                        t('projectShow.tab.webhooks')
                    }}</TabsTrigger>
                </TabsList>
                <TabsContent value="installation" class="min-w-0">
                    <Card data-tour="project-setup" class="project-setup-card">
                        <CardHeader>
                            <h2 class="text-base leading-snug font-medium cn-font-heading">
                                {{ t('projectShow.setupTitle') }}
                            </h2>
                            <CardDescription>{{ t('projectShow.setupDescription') }}</CardDescription>
                        </CardHeader>
                        <CardContent class="flex flex-col gap-8">
                            <section
                                id="project-origins"
                                aria-labelledby="origin-step-title"
                                class="flex flex-col gap-4"
                            >
                                <div class="flex flex-col gap-1">
                                    <h3 id="origin-step-title" class="text-base font-semibold">
                                        {{ t('projectShow.stepAuthorize') }}
                                    </h3>
                                    <p class="text-sm text-muted-foreground">
                                        {{ t('projectShow.originDescription') }}
                                    </p>
                                </div>
                                <div v-if="props.origins.length" class="flex flex-col gap-3">
                                    <div
                                        v-for="origin in props.origins"
                                        :key="origin.id"
                                        class="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between"
                                    >
                                        <div class="flex min-w-0 flex-col items-start gap-2">
                                            <Badge variant="outline" class="break-all">{{ origin.origin }}</Badge>
                                            <span class="text-sm text-muted-foreground">{{
                                                t('projectShow.originAuthorized')
                                            }}</span>
                                            <p v-if="origin.last_seen_at" class="text-sm text-muted-foreground">
                                                {{ t('projectShow.lastDetected') }}
                                                <time :datetime="origin.last_seen_at">{{
                                                    formatDate(origin.last_seen_at)
                                                }}</time>
                                            </p>
                                            <p v-else class="text-sm text-muted-foreground">
                                                {{ t('projectShow.widgetNotDetected') }}
                                            </p>
                                        </div>
                                        <div class="flex flex-wrap items-center gap-2">
                                            <Button as-child variant="outline">
                                                <a :href="origin.origin" target="_blank" rel="noopener noreferrer">
                                                    {{ t('projectShow.openWebsite') }}
                                                </a>
                                            </Button>
                                            <ActionConfirmationDialog
                                                :title="t('projectShow.confirmRemoveOriginTitle')"
                                                :description="t('projectShow.confirmRemoveOriginDescription')"
                                                :subject="origin.origin"
                                                :cancel-label="t('projects.cancel')"
                                                :confirm-label="t('projectShow.removeOrigin')"
                                                @confirm="removeOrigin(origin.id)"
                                            >
                                                <Button
                                                    type="button"
                                                    variant="destructive"
                                                    size="sm"
                                                    :aria-label="`${t('projectShow.removeOrigin')}: ${origin.origin}`"
                                                >
                                                    {{ t('projectShow.removeOrigin') }}
                                                </Button>
                                            </ActionConfirmationDialog>
                                        </div>
                                    </div>
                                </div>
                                <p v-else class="text-sm text-muted-foreground">{{ t('projectShow.noOrigins') }}</p>
                                <form class="flex flex-col gap-4" @submit.prevent="addOrigin">
                                    <FieldGroup>
                                        <Field :data-invalid="originError ? 'true' : undefined">
                                            <FieldLabel for="website-origin">{{
                                                t('projects.originLabel')
                                            }}</FieldLabel>
                                            <Input
                                                id="website-origin"
                                                name="origin"
                                                type="url"
                                                inputmode="url"
                                                autocomplete="url"
                                                autocapitalize="none"
                                                autocorrect="off"
                                                spellcheck="false"
                                                required
                                                maxlength="512"
                                                :placeholder="t('projects.originPlaceholder')"
                                                :model-value="originValue"
                                                :aria-invalid="Boolean(originError)"
                                                :aria-describedby="
                                                    originError
                                                        ? 'website-origin-help website-origin-error'
                                                        : 'website-origin-help'
                                                "
                                                @update:model-value="updateOrigin"
                                            />
                                            <p id="website-origin-help" class="text-sm text-muted-foreground">
                                                {{ t('projectShow.originDescription') }}
                                            </p>
                                            <FieldError v-if="originError" id="website-origin-error">
                                                {{ translateFieldError('origin') }}
                                            </FieldError>
                                        </Field>
                                    </FieldGroup>
                                    <Button type="submit" variant="outline" :disabled="originProcessing">
                                        {{ originProcessing ? t('projectShow.adding') : t('projectShow.addOrigin') }}
                                    </Button>
                                </form>
                            </section>

                            <section aria-labelledby="install-step-title" class="flex flex-col gap-4">
                                <div class="flex flex-col gap-1">
                                    <h3 id="install-step-title" class="text-base font-semibold">
                                        {{ t('projectShow.stepInstall') }}
                                    </h3>
                                    <p class="text-sm text-muted-foreground">
                                        {{ t('projectShow.installInstructions') }}
                                    </p>
                                </div>
                                <pre
                                    class="overflow-x-auto rounded-lg bg-muted p-4 text-sm"
                                ><code>{{ loaderSnippet }}</code></pre>
                                <div class="flex flex-wrap items-center gap-3">
                                    <Button variant="outline" @click="copySnippet">{{
                                        t('projectShow.copySnippet')
                                    }}</Button>
                                    <output class="text-sm text-muted-foreground">{{
                                        copyMessageKey ? t(copyMessageKey) : ''
                                    }}</output>
                                </div>
                                <p class="text-sm text-muted-foreground">{{ t('projectShow.embedDescription') }}</p>
                            </section>

                            <section aria-labelledby="verify-step-title" class="flex flex-col gap-4">
                                <div class="flex flex-col gap-1">
                                    <h3 id="verify-step-title" class="text-base font-semibold">
                                        {{ t('projectShow.stepVerify') }}
                                    </h3>
                                    <p class="text-sm text-muted-foreground">
                                        {{ t('projectShow.verifyInstructions') }}
                                    </p>
                                </div>
                                <div class="flex flex-wrap items-center gap-3">
                                    <Button
                                        variant="outline"
                                        :disabled="checkingStatus || props.origins.length === 0"
                                        @click="refreshStatus"
                                    >
                                        {{
                                            checkingStatus
                                                ? t('projectShow.refreshingStatus')
                                                : t('projectShow.refreshStatus')
                                        }}
                                    </Button>
                                    <output class="text-sm text-muted-foreground">{{
                                        statusMessageKey ? t(statusMessageKey) : ''
                                    }}</output>
                                </div>
                                <p class="text-sm font-medium">
                                    {{
                                        props.hasFeedback
                                            ? t('projectShow.firstFeedbackReceived')
                                            : t('projectShow.firstFeedbackPending')
                                    }}
                                </p>
                            </section>
                        </CardContent>
                    </Card>
                </TabsContent>
                <TabsContent value="appearance" class="min-w-0">
                    <WidgetAppearanceEditor :project="props.project" />
                </TabsContent>
                <TabsContent v-if="props.canManageWebhooks" value="webhooks" class="min-w-0">
                    <Card>
                        <CardHeader>
                            <h2 class="text-base leading-snug font-medium cn-font-heading">
                                {{ t('projectShow.webhooksTitle') }}
                            </h2>
                            <CardDescription>{{ t('projectShow.webhooksDescription') }}</CardDescription>
                        </CardHeader>
                        <CardContent class="flex flex-col gap-6">
                            <section
                                v-if="webhookSecret"
                                aria-labelledby="webhook-secret-title"
                                class="flex flex-col gap-3 rounded-lg border p-4"
                            >
                                <div class="flex flex-col gap-1">
                                    <h3 id="webhook-secret-title" class="font-semibold" aria-live="polite">
                                        {{ t('projectShow.webhookSecretTitle') }}
                                    </h3>
                                    <p class="text-sm text-muted-foreground">
                                        {{ t('projectShow.webhookSecretHelp') }}
                                    </p>
                                </div>
                                <code class="break-all rounded bg-muted p-3 text-sm">{{ webhookSecret }}</code>
                                <div class="flex flex-wrap items-center gap-3">
                                    <Button variant="outline" @click="copyWebhookSecret">{{
                                        t('projectShow.webhookCopySecret')
                                    }}</Button>
                                    <output class="text-sm text-muted-foreground" aria-live="polite">
                                        {{ copyMessageKey ? t(copyMessageKey) : '' }}
                                    </output>
                                </div>
                            </section>

                            <div v-if="props.webhook" class="flex flex-col gap-3 rounded-lg border p-4">
                                <div class="flex flex-wrap items-center justify-between gap-3">
                                    <Badge :variant="props.webhook.active ? 'default' : 'outline'">
                                        {{
                                            props.webhook.active
                                                ? t('projectShow.webhookActive')
                                                : t('projectShow.webhookInactive')
                                        }}
                                    </Badge>
                                    <span class="break-all text-sm text-muted-foreground">{{
                                        props.webhook.endpoint_url
                                    }}</span>
                                </div>
                                <div class="flex flex-wrap gap-2">
                                    <ActionConfirmationDialog
                                        :title="t('projectShow.confirmRotateWebhookTitle')"
                                        :description="t('projectShow.confirmRotateWebhookDescription')"
                                        :subject="props.webhook.endpoint_url"
                                        :cancel-label="t('projects.cancel')"
                                        :confirm-label="t('projectShow.webhookRotate')"
                                        @confirm="rotateWebhookSecret"
                                    >
                                        <Button type="button" variant="outline">
                                            {{ t('projectShow.webhookRotate') }}
                                        </Button>
                                    </ActionConfirmationDialog>
                                    <ActionConfirmationDialog
                                        v-if="props.webhook.active"
                                        :title="t('projectShow.confirmDisableWebhookTitle')"
                                        :description="t('projectShow.confirmDisableWebhookDescription')"
                                        :subject="props.webhook.endpoint_url"
                                        :cancel-label="t('projects.cancel')"
                                        :confirm-label="t('projectShow.webhookDisable')"
                                        @confirm="disableWebhook"
                                    >
                                        <Button type="button" variant="destructive">
                                            {{ t('projectShow.webhookDisable') }}
                                        </Button>
                                    </ActionConfirmationDialog>
                                </div>
                            </div>

                            <form class="flex flex-col gap-4" @submit.prevent="saveWebhook">
                                <FieldGroup>
                                    <Field :data-invalid="webhookError ? 'true' : undefined">
                                        <label
                                            for="webhook-endpoint-url"
                                            class="flex w-fit items-center gap-2 leading-snug text-sm font-medium select-none"
                                        >
                                            {{ t('projectShow.webhookEndpoint') }}
                                        </label>
                                        <Input
                                            id="webhook-endpoint-url"
                                            v-model="webhookForm.endpoint_url"
                                            name="endpoint_url"
                                            type="url"
                                            inputmode="url"
                                            autocomplete="url"
                                            autocapitalize="none"
                                            autocorrect="off"
                                            spellcheck="false"
                                            required
                                            maxlength="2048"
                                            :placeholder="t('projectShow.webhookEndpointPlaceholder')"
                                            :aria-invalid="Boolean(webhookError)"
                                            :aria-describedby="
                                                webhookError
                                                    ? 'webhook-endpoint-help webhook-endpoint-error'
                                                    : 'webhook-endpoint-help'
                                            "
                                        />
                                        <p id="webhook-endpoint-help" class="text-sm text-muted-foreground">
                                            {{ t('projectShow.webhookEndpointHelp') }}
                                        </p>
                                        <FieldError v-if="webhookError" id="webhook-endpoint-error">
                                            {{ translateFieldError('webhookEndpoint') }}
                                        </FieldError>
                                    </Field>
                                </FieldGroup>
                                <Button type="submit" :disabled="webhookForm.processing">
                                    {{
                                        webhookForm.processing
                                            ? t('projectShow.webhookSaving')
                                            : props.webhook
                                              ? t('projectShow.webhookUpdate')
                                              : t('projectShow.webhookSave')
                                    }}
                                </Button>
                            </form>

                            <section aria-labelledby="webhook-deliveries-title" class="flex flex-col gap-3">
                                <div class="flex flex-wrap items-center justify-between gap-2">
                                    <h3 id="webhook-deliveries-title" class="font-semibold">
                                        {{
                                            t(
                                                props.webhookHistory
                                                    ? 'projectShow.webhookFailedTitle'
                                                    : 'projectShow.webhookDeliveriesTitle',
                                            )
                                        }}
                                    </h3>
                                    <Link
                                        class="text-sm underline"
                                        :href="
                                            workspacePath(
                                                `/projects/${props.project.id}${props.webhookHistory ? '?tab=webhooks' : '?tab=webhooks&deliveries=failed'}`,
                                            )
                                        "
                                        preserve-scroll
                                    >
                                        {{
                                            t(
                                                props.webhookHistory
                                                    ? 'projectShow.webhookDeliveriesTitle'
                                                    : 'projectShow.webhookFailedTitle',
                                            )
                                        }}
                                    </Link>
                                </div>
                                <p v-if="props.webhookDeliveries.length === 0" class="text-sm text-muted-foreground">
                                    {{
                                        t(
                                            props.webhookHistory
                                                ? 'projectShow.webhookFailedEmpty'
                                                : 'projectShow.webhookDeliveriesEmpty',
                                        )
                                    }}
                                </p>
                                <ul v-else class="flex flex-col gap-3">
                                    <li
                                        v-for="delivery in props.webhookDeliveries"
                                        :key="delivery.id"
                                        class="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between"
                                    >
                                        <div class="flex min-w-0 flex-col gap-2">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <Badge variant="outline">{{
                                                    webhookEventLabel(delivery.event_type)
                                                }}</Badge>
                                                <Badge>{{ webhookStatusLabel(delivery.delivery_status) }}</Badge>
                                            </div>
                                            <time class="text-sm text-muted-foreground" :datetime="delivery.created_at">
                                                {{ formatDate(delivery.created_at) }}
                                            </time>
                                            <p class="text-sm text-muted-foreground">
                                                {{ t('projectShow.webhookAttempts') }}: {{ delivery.attempts }}
                                            </p>
                                            <p v-if="delivery.failure_detail" class="text-sm text-destructive">
                                                {{ t('projectShow.webhookFailure') }}
                                            </p>
                                        </div>
                                        <div
                                            v-if="delivery.delivery_status === 'failed'"
                                            class="flex flex-col items-start gap-2"
                                        >
                                            <p
                                                v-if="props.webhook?.active !== true"
                                                :id="`webhook-retry-help-${delivery.id}`"
                                                class="text-sm text-muted-foreground"
                                            >
                                                {{ t('projectShow.webhookRetryRequiresActive') }}
                                            </p>
                                            <Button
                                                variant="outline"
                                                :aria-describedby="
                                                    props.webhook?.active !== true
                                                        ? `webhook-retry-help-${delivery.id}`
                                                        : undefined
                                                "
                                                :disabled="
                                                    retryingWebhookDeliveryId === delivery.id ||
                                                    props.webhook?.active !== true
                                                "
                                                @click="retryWebhookDelivery(delivery.id)"
                                            >
                                                {{
                                                    retryingWebhookDeliveryId === delivery.id
                                                        ? t('projectShow.webhookRetrying')
                                                        : t('projectShow.webhookRetry')
                                                }}
                                            </Button>
                                        </div>
                                    </li>
                                </ul>
                                <div v-if="props.webhookHistory" class="flex gap-4 text-sm">
                                    <Link
                                        v-if="props.webhookHistory.previousUrl"
                                        :href="props.webhookHistory.previousUrl"
                                        class="underline"
                                        preserve-scroll
                                    >
                                        {{ t('projectShow.webhookPrevious') }}
                                    </Link>
                                    <Link
                                        v-if="props.webhookHistory.nextUrl"
                                        :href="props.webhookHistory.nextUrl"
                                        class="underline"
                                        preserve-scroll
                                    >
                                        {{ t('projectShow.webhookNext') }}
                                    </Link>
                                </div>
                            </section>
                        </CardContent>
                    </Card>
                </TabsContent>
                <TabsContent v-if="props.canManageTrackers" value="trackers" class="min-w-0">
                    <Card>
                        <CardHeader>
                            <h2 class="text-base leading-snug font-medium cn-font-heading">
                                {{ t('projectShow.trackersTitle') }}
                            </h2>
                            <CardDescription>{{ t('projectShow.trackersDescription') }}</CardDescription>
                        </CardHeader>
                        <CardContent>
                            <form class="flex max-w-xl flex-col gap-5" @submit.prevent="saveTrackers">
                                <FieldGroup>
                                    <Field :data-invalid="trackerGithubError ? 'true' : undefined">
                                        <FieldLabel for="tracker-github-repository">
                                            {{ t('projectShow.trackerGithubLabel') }}
                                        </FieldLabel>
                                        <Input
                                            id="tracker-github-repository"
                                            v-model="trackerForm.github_repository"
                                            type="text"
                                            autocomplete="off"
                                            autocapitalize="none"
                                            autocorrect="off"
                                            spellcheck="false"
                                            maxlength="200"
                                            :placeholder="t('projectShow.trackerGithubPlaceholder')"
                                            :aria-invalid="Boolean(trackerGithubError)"
                                            :aria-describedby="
                                                trackerGithubError
                                                    ? 'tracker-github-help tracker-github-error'
                                                    : 'tracker-github-help'
                                            "
                                        />
                                        <p id="tracker-github-help" class="text-sm text-muted-foreground">
                                            {{ t('projectShow.trackerGithubHelp') }}
                                        </p>
                                        <FieldError v-if="trackerGithubError" id="tracker-github-error">
                                            {{ trackerGithubError }}
                                        </FieldError>
                                    </Field>

                                    <Field :data-invalid="trackerLinearWorkspaceError ? 'true' : undefined">
                                        <FieldLabel for="tracker-linear-workspace">
                                            {{ t('projectShow.trackerLinearWorkspaceLabel') }}
                                        </FieldLabel>
                                        <Input
                                            id="tracker-linear-workspace"
                                            v-model="trackerForm.linear_workspace"
                                            type="text"
                                            autocomplete="off"
                                            autocapitalize="none"
                                            autocorrect="off"
                                            spellcheck="false"
                                            maxlength="100"
                                            :placeholder="t('projectShow.trackerLinearWorkspacePlaceholder')"
                                            :aria-invalid="Boolean(trackerLinearWorkspaceError)"
                                            :aria-describedby="
                                                trackerLinearWorkspaceError
                                                    ? 'tracker-linear-workspace-help tracker-linear-workspace-error'
                                                    : 'tracker-linear-workspace-help'
                                            "
                                        />
                                        <p id="tracker-linear-workspace-help" class="text-sm text-muted-foreground">
                                            {{ t('projectShow.trackerLinearWorkspaceHelp') }}
                                        </p>
                                        <FieldError
                                            v-if="trackerLinearWorkspaceError"
                                            id="tracker-linear-workspace-error"
                                        >
                                            {{ trackerLinearWorkspaceError }}
                                        </FieldError>
                                    </Field>

                                    <Field :data-invalid="trackerLinearTeamError ? 'true' : undefined">
                                        <FieldLabel for="tracker-linear-team">
                                            {{ t('projectShow.trackerLinearTeamLabel') }}
                                        </FieldLabel>
                                        <Input
                                            id="tracker-linear-team"
                                            v-model="trackerForm.linear_team_key"
                                            type="text"
                                            autocomplete="off"
                                            autocapitalize="characters"
                                            autocorrect="off"
                                            spellcheck="false"
                                            maxlength="32"
                                            :placeholder="t('projectShow.trackerLinearTeamPlaceholder')"
                                            :aria-invalid="Boolean(trackerLinearTeamError)"
                                            :aria-describedby="
                                                trackerLinearTeamError
                                                    ? 'tracker-linear-team-help tracker-linear-team-error'
                                                    : 'tracker-linear-team-help'
                                            "
                                        />
                                        <p id="tracker-linear-team-help" class="text-sm text-muted-foreground">
                                            {{ t('projectShow.trackerLinearTeamHelp') }}
                                        </p>
                                        <FieldError v-if="trackerLinearTeamError" id="tracker-linear-team-error">
                                            {{ trackerLinearTeamError }}
                                        </FieldError>
                                    </Field>
                                </FieldGroup>

                                <div class="flex flex-wrap items-center gap-3">
                                    <Button type="submit" :disabled="trackerForm.processing">
                                        {{
                                            trackerForm.processing
                                                ? t('projectShow.trackerSaving')
                                                : t('projectShow.trackerSave')
                                        }}
                                    </Button>
                                    <p v-if="trackerSaved" role="status" class="text-sm text-muted-foreground">
                                        {{ t('projectShow.trackerSaved') }}
                                    </p>
                                </div>
                            </form>
                        </CardContent>
                    </Card>
                </TabsContent>
                <TabsContent value="feedback" class="min-w-0">
                    <section class="flex flex-col gap-4">
                        <div class="flex flex-col gap-3">
                            <h2 class="text-lg font-medium">{{ t('projectShow.feedback') }}</h2>
                            <div class="flex flex-col gap-2 sm:flex-row sm:items-center">
                                <ToggleGroup
                                    type="single"
                                    variant="outline"
                                    size="sm"
                                    :model-value="selectedStatus"
                                    :aria-label="t('dashboard.filterStatus')"
                                    @update:model-value="filterStatus"
                                >
                                    <ToggleGroupItem value="all">{{ t('status.all') }}</ToggleGroupItem>
                                    <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{
                                        t('status.new')
                                    }}</ToggleGroupItem>
                                    <ToggleGroupItem :value="FEEDBACK_STATUS.InProgress">{{
                                        t('status.inProgress')
                                    }}</ToggleGroupItem>
                                    <ToggleGroupItem :value="FEEDBACK_STATUS.Resolved">{{
                                        t('status.resolved')
                                    }}</ToggleGroupItem>
                                </ToggleGroup>
                                <Select :model-value="selectedCategory" @update:model-value="filterCategory">
                                    <SelectTrigger class="w-full sm:w-48" :aria-label="t('dashboard.filterCategory')">
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectGroup>
                                            <SelectItem value="all">{{ t('category.all') }}</SelectItem>
                                            <SelectItem
                                                v-for="category in FEEDBACK_CATEGORY_VALUES"
                                                :key="category"
                                                :value="category"
                                            >
                                                {{ t(`category.${category}`) }}
                                            </SelectItem>
                                            <SelectItem value="uncategorized">{{
                                                t('category.uncategorized')
                                            }}</SelectItem>
                                        </SelectGroup>
                                    </SelectContent>
                                </Select>
                            </div>
                            <form class="flex gap-2" @submit.prevent="searchFeedback">
                                <Input
                                    v-model="search"
                                    type="search"
                                    maxlength="200"
                                    :aria-label="t('dashboard.searchLabel')"
                                    :placeholder="t('dashboard.searchPlaceholder')"
                                />
                                <Button type="submit" variant="outline">{{ t('dashboard.search') }}</Button>
                            </form>
                        </div>
                        <FeedbackList :messages="props.messages" :pagination="props.pagination" />
                    </section>
                </TabsContent>
            </TabsRoot>
        </div>
    </AppLayout>
</template>

<style scoped>
.project-setup-card {
    gap: 0.75rem;
    padding-block: 0.75rem;
}

.project-setup-card :deep([data-slot='card-content']) {
    gap: 1.5rem;
}

.project-setup-card :deep(section[aria-labelledby]) {
    gap: 0.75rem;
}
</style>
