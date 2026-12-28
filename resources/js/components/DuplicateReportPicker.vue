<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { Badge, type BadgeVariants } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Spinner } from '@/components/ui/spinner';
import { FEEDBACK_STATUS, type DuplicateCandidate, type FeedbackStatus } from '@/types/feedback';
import { formatDate, t, type TranslationKey } from '@/i18n';

const props = defineProps<{
    candidatesUrl: string;
    processing: boolean;
    error?: string;
    refreshKey: number;
}>();

const emit = defineEmits<{
    submit: [candidateId: number];
}>();

const statusKeys: Record<FeedbackStatus, TranslationKey> = {
    [FEEDBACK_STATUS.New]: 'status.new',
    [FEEDBACK_STATUS.InProgress]: 'status.inProgress',
    [FEEDBACK_STATUS.Resolved]: 'status.resolved',
};

const query = ref('');
const candidates = ref<DuplicateCandidate[]>([]);
const selected = ref<DuplicateCandidate | null>(null);
const loading = ref(false);
const hasLoaded = ref(false);
const searchFailed = ref(false);
const localError = ref('');

let debounceTimer: ReturnType<typeof setTimeout> | undefined;
let activeController: AbortController | undefined;

const effectiveError = computed(() => props.error || localError.value);

function statusLabel(status: FeedbackStatus): string {
    return t(statusKeys[status]);
}

function statusVariant(status: FeedbackStatus): BadgeVariants['variant'] {
    if (status === FEEDBACK_STATUS.Resolved) {
        return 'secondary';
    }

    return status === FEEDBACK_STATUS.InProgress ? 'outline' : 'default';
}

async function fetchCandidates(searchTerm: string): Promise<void> {
    activeController?.abort();
    const controller = new AbortController();
    activeController = controller;
    loading.value = true;
    searchFailed.value = false;

    try {
        const trimmed = searchTerm.trim();
        const url = trimmed ? `${props.candidatesUrl}?q=${encodeURIComponent(trimmed)}` : props.candidatesUrl;
        const response = await fetch(url, {
            headers: { Accept: 'application/json' },
            credentials: 'same-origin',
            signal: controller.signal,
        });
        if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
        }
        const data = (await response.json()) as { candidates?: DuplicateCandidate[] };
        if (controller.signal.aborted) {
            return;
        }
        candidates.value = Array.isArray(data.candidates) ? data.candidates : [];
        hasLoaded.value = true;
    } catch (err) {
        if (err instanceof DOMException && err.name === 'AbortError') {
            return;
        }
        searchFailed.value = true;
        candidates.value = [];
    } finally {
        if (activeController === controller) {
            loading.value = false;
        }
    }
}

function scheduleSearch(): void {
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
        void fetchCandidates(query.value);
    }, 200);
}

function handleFocus(): void {
    if (!hasLoaded.value && !loading.value) {
        void fetchCandidates(query.value);
    }
}

function selectCandidate(candidate: DuplicateCandidate): void {
    selected.value = candidate;
    localError.value = '';
}

function clearSelection(): void {
    selected.value = null;
}

function submitSelection(): void {
    if (!selected.value) {
        localError.value = t('feedback.duplicateSelectRequired');
        return;
    }
    localError.value = '';
    emit('submit', selected.value.id);
}

watch(query, () => {
    selected.value = null;
    scheduleSearch();
});

watch(
    () => props.refreshKey,
    () => {
        selected.value = null;
        query.value = '';
        localError.value = '';
        if (hasLoaded.value) {
            void fetchCandidates('');
        }
    },
);

onUnmounted(() => {
    clearTimeout(debounceTimer);
    activeController?.abort();
});
</script>

<template>
    <form class="flex flex-col gap-4" @submit.prevent="submitSelection">
        <FieldGroup>
            <Field :data-invalid="effectiveError ? 'true' : undefined">
                <FieldLabel for="duplicate-candidate-search">{{ t('feedback.duplicateSearchLabel') }}</FieldLabel>
                <Input
                    id="duplicate-candidate-search"
                    v-model="query"
                    :aria-describedby="effectiveError ? 'duplicate-candidate-error' : undefined"
                    :aria-invalid="Boolean(effectiveError)"
                    :aria-label="t('feedback.duplicateSearchLabel')"
                    :placeholder="t('feedback.duplicateSearchPlaceholder')"
                    class="h-11"
                    maxlength="200"
                    type="search"
                    @focus="handleFocus"
                />
                <FieldError v-if="effectiveError" id="duplicate-candidate-error" role="alert">
                    {{ effectiveError }}
                </FieldError>
            </Field>
        </FieldGroup>

        <div v-if="selected" class="flex flex-col gap-2 rounded-lg border border-primary/50 bg-accent/40 p-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-xs font-medium text-muted-foreground">{{ t('feedback.duplicateSelected') }}</span>
                <Button class="min-h-11" size="sm" type="button" variant="ghost" @click="clearSelection">
                    {{ t('feedback.duplicateClearSelection') }}
                </Button>
            </div>
            <p class="line-clamp-2 whitespace-pre-wrap wrap-anywhere text-sm leading-5">
                {{ selected.message }}
            </p>
            <div class="flex flex-wrap items-center gap-2">
                <Badge :variant="statusVariant(selected.status)">{{ statusLabel(selected.status) }}</Badge>
                <time :datetime="selected.created_at" class="text-xs text-muted-foreground">
                    {{ formatDate(selected.created_at) }}
                </time>
            </div>
        </div>

        <p
            v-if="loading && !selected"
            role="status"
            class="inline-flex items-center gap-2 text-xs text-muted-foreground"
        >
            <Spinner class="size-3.5" />
            <span>{{ t('feedback.duplicateSearching') }}</span>
        </p>
        <p v-else-if="searchFailed && !selected" role="alert" class="text-xs text-destructive">
            {{ t('feedback.duplicateSearchFailed') }}
        </p>
        <p v-else-if="hasLoaded && !selected && candidates.length === 0" class="text-xs text-muted-foreground">
            {{ t('feedback.duplicateNoCandidates') }}
        </p>
        <ul
            v-else-if="!selected && candidates.length > 0"
            :aria-label="t('feedback.duplicateSearchLabel')"
            class="flex max-h-64 flex-col gap-2 overflow-y-auto"
        >
            <li v-for="candidate in candidates" :key="candidate.id">
                <button
                    class="flex min-h-11 w-full flex-col gap-1.5 rounded-lg border border-border bg-card p-3 text-left transition-colors hover:bg-accent/50 focus-visible:outline-2 focus-visible:outline-offset-2"
                    type="button"
                    @click="selectCandidate(candidate)"
                >
                    <p class="line-clamp-2 whitespace-pre-wrap wrap-anywhere text-sm leading-5">
                        {{ candidate.message }}
                    </p>
                    <div class="flex flex-wrap items-center gap-2">
                        <Badge :variant="statusVariant(candidate.status)">{{ statusLabel(candidate.status) }}</Badge>
                        <time :datetime="candidate.created_at" class="text-xs text-muted-foreground">
                            {{ formatDate(candidate.created_at) }}
                        </time>
                    </div>
                </button>
            </li>
        </ul>

        <Button :disabled="processing || !selected" class="min-h-11" type="submit" variant="outline">
            <Spinner v-if="processing" data-icon="inline-start" />
            {{ t('feedback.linkDuplicate') }}
        </Button>
    </form>
</template>
