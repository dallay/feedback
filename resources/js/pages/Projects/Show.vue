<script setup lang="ts">
import { computed, ref } from 'vue';
import { Link, router, useForm } from '@inertiajs/vue3';
import AppLayout from '@/layouts/AppLayout.vue';
import FeedbackList from '@/components/FeedbackList.vue';
import WidgetAppearanceEditor from '@/components/WidgetAppearanceEditor.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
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
} from '@/types/feedback';
import { formatDate, t, translateFieldError, type TranslationKey } from '@/i18n';
import { isFeedbackCategoryFilter } from '@/widget/category';

const props = defineProps<{
    project: Project;
    origins: ProjectOrigin[];
    hasFeedback: boolean;
    messages: FeedbackMessage[];
    pagination: FeedbackPagination;
    selectedStatus: FeedbackFilter;
    selectedCategory: FeedbackCategoryFilter;
    selectedSearch: string;
}>();

const originForm = useForm({ origin: '' });
const originValue = computed({
    get: () => originForm.origin,
    set: (value: string | number) => {
        originForm.origin = String(value);
    },
});
const originError = computed(() => originForm.errors.origin);
const originProcessing = computed(() => originForm.processing);
const copyMessageKey = ref<TranslationKey | null>(null);
const statusMessageKey = ref<TranslationKey | null>(null);
const checkingStatus = ref(false);
const selectedStatus = ref<FeedbackFilter>(props.selectedStatus);
const selectedCategory = ref<FeedbackCategoryFilter>(props.selectedCategory);
const search = ref(props.selectedSearch);
const loaderSnippet = computed(() => {
    const applicationOrigin = typeof window === 'undefined' ? '' : window.location.origin;
    const closingScriptTag = '</' + 'script>';

    return `<script src="${applicationOrigin}/feedback-loader.js" data-project-id="${props.project.id}" async>${closingScriptTag}`;
});

function updateOrigin(value: string | number): void {
    originValue.value = String(value);
}

function addOrigin(): void {
    originForm.post(`/projects/${props.project.id}/origins`, {
        preserveScroll: true,
        onSuccess: () => originForm.reset('origin'),
    });
}

function removeOrigin(originId: number): void {
    router.delete(`/projects/${props.project.id}/origins/${originId}`, { preserveScroll: true });
}

function searchFeedback(): void {
    router.get(
        `/projects/${props.project.id}`,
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
        `/projects/${props.project.id}`,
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
        `/projects/${props.project.id}`,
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
                <Link href="/projects">{{ t('projectShow.back') }}</Link>
            </Button>

            <Card>
                <CardHeader>
                    <h2 class="text-base leading-snug font-medium cn-font-heading">
                        {{ t('projectShow.setupTitle') }}
                    </h2>
                    <CardDescription>{{ t('projectShow.setupDescription') }}</CardDescription>
                </CardHeader>
                <CardContent class="flex flex-col gap-8">
                    <section aria-labelledby="origin-step-title" class="flex flex-col gap-4">
                        <div class="flex flex-col gap-1">
                            <h3 id="origin-step-title" class="text-base font-semibold">
                                {{ t('projectShow.stepAuthorize') }}
                            </h3>
                            <p class="text-sm text-muted-foreground">{{ t('projectShow.originDescription') }}</p>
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
                                </div>
                                <Button
                                    variant="destructive"
                                    size="sm"
                                    :aria-label="`${t('projectShow.removeOrigin')}: ${origin.origin}`"
                                    @click="removeOrigin(origin.id)"
                                >
                                    {{ t('projectShow.removeOrigin') }}
                                </Button>
                            </div>
                        </div>
                        <p v-else class="text-sm text-muted-foreground">{{ t('projectShow.noOrigins') }}</p>
                        <form class="flex flex-col gap-4" @submit.prevent="addOrigin">
                            <FieldGroup>
                                <Field :data-invalid="originError ? 'true' : undefined">
                                    <FieldLabel for="website-origin">{{ t('projects.originLabel') }}</FieldLabel>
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
                            <p class="text-sm text-muted-foreground">{{ t('projectShow.installInstructions') }}</p>
                        </div>
                        <pre
                            class="overflow-x-auto rounded-lg bg-muted p-4 text-sm"
                        ><code>{{ loaderSnippet }}</code></pre>
                        <div class="flex flex-wrap items-center gap-3">
                            <Button variant="outline" @click="copySnippet">{{ t('projectShow.copySnippet') }}</Button>
                            <span role="status" class="text-sm text-muted-foreground">{{
                                copyMessageKey ? t(copyMessageKey) : ''
                            }}</span>
                        </div>
                        <p class="text-sm text-muted-foreground">{{ t('projectShow.embedDescription') }}</p>
                    </section>

                    <section aria-labelledby="verify-step-title" class="flex flex-col gap-4">
                        <div class="flex flex-col gap-1">
                            <h3 id="verify-step-title" class="text-base font-semibold">
                                {{ t('projectShow.stepVerify') }}
                            </h3>
                            <p class="text-sm text-muted-foreground">{{ t('projectShow.verifyInstructions') }}</p>
                        </div>
                        <div v-if="props.origins.length" class="flex flex-col gap-3">
                            <div
                                v-for="origin in props.origins"
                                :key="origin.id"
                                class="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between"
                            >
                                <div class="flex min-w-0 flex-col gap-2">
                                    <Badge variant="outline" class="w-fit break-all">{{ origin.origin }}</Badge>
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
                                <Button as-child variant="outline">
                                    <a :href="origin.origin" target="_blank" rel="noopener noreferrer">
                                        {{ t('projectShow.openWebsite') }}
                                    </a>
                                </Button>
                            </div>
                        </div>
                        <div class="flex flex-wrap items-center gap-3">
                            <Button
                                variant="outline"
                                :disabled="checkingStatus || props.origins.length === 0"
                                @click="refreshStatus"
                            >
                                {{
                                    checkingStatus ? t('projectShow.refreshingStatus') : t('projectShow.refreshStatus')
                                }}
                            </Button>
                            <span role="status" class="text-sm text-muted-foreground">{{
                                statusMessageKey ? t(statusMessageKey) : ''
                            }}</span>
                        </div>
                        <p role="status" class="text-sm font-medium">
                            {{
                                props.hasFeedback
                                    ? t('projectShow.firstFeedbackReceived')
                                    : t('projectShow.firstFeedbackPending')
                            }}
                        </p>
                    </section>
                </CardContent>
            </Card>

            <WidgetAppearanceEditor :project="props.project" />

            <section class="grid gap-6 lg:grid-cols-[minmax(0,0.8fr)_minmax(0,1.2fr)]">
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
                                <ToggleGroupItem :value="FEEDBACK_STATUS.New">{{ t('status.new') }}</ToggleGroupItem>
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
                                        <SelectItem value="uncategorized">{{ t('category.uncategorized') }}</SelectItem>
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
            </section>
        </div>
    </AppLayout>
</template>
