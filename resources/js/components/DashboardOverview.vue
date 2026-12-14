<script setup lang="ts">
import { CheckCircle2, Clock3, Inbox, Mail } from '@lucide/vue';
import { computed } from 'vue';
import { Card } from '@/components/ui/card';
import { currentLocale, t } from '@/i18n';
import type { DashboardMetrics, MetricsDays } from '@/types/dashboard-metrics';

const props = defineProps<{ metrics: DashboardMetrics }>();
const emit = defineEmits<{ rangeChange: [days: MetricsDays] }>();

const ranges = [
    { days: 7, label: 'metrics.range7' },
    { days: 30, label: 'metrics.range30' },
    { days: 90, label: 'metrics.range90' },
] as const;

const cards = computed(
    () =>
        [
            { label: 'metrics.received', value: props.metrics.received, icon: Inbox },
            { label: 'status.new', value: props.metrics.new, icon: Mail },
            { label: 'status.inProgress', value: props.metrics.inProgress, icon: Clock3 },
            { label: 'status.resolved', value: props.metrics.resolved, icon: CheckCircle2 },
        ] as const,
);
const number = computed(() => new Intl.NumberFormat(currentLocale.value));
const date = computed(
    () =>
        new Intl.DateTimeFormat(currentLocale.value, {
            month: 'short',
            day: 'numeric',
            timeZone: 'UTC',
        }),
);

const view = { width: 900, height: 164 };
const plot = computed(() => {
    const { activity } = props.metrics;
    const max = Math.max(1, ...activity.map(({ count }) => count));
    const intervals = Math.max(1, activity.length - 1);
    const points = activity
        .map(({ count }, i) =>
            [(view.width * i) / intervals, view.height - (count / max) * (view.height - 8)].join(','),
        )
        .join(' ');
    return {
        max,
        points,
        area: ['0,' + view.height, points, view.width + ',' + view.height].join(' '),
        labels: activity.filter((_, i) => i === 0 || i === Math.floor(intervals / 2) || i === intervals),
    };
});

function dayLabel(day: string): string {
    return date.value.format(new Date(day + 'T00:00:00Z'));
}
</script>

<template>
    <section aria-labelledby="dashboard-overview-title" class="grid min-w-0 gap-4">
        <div class="flex flex-wrap items-end justify-between gap-3">
            <div class="grid gap-1">
                <h2 id="dashboard-overview-title" class="text-xl font-semibold tracking-tight">
                    {{ t('metrics.overview') }}
                </h2>
                <p class="text-sm text-muted-foreground">{{ t('metrics.description') }}</p>
                <a
                    href="#dashboard-messages"
                    class="w-fit rounded text-sm font-medium underline underline-offset-4 focus-visible:outline-2 focus-visible:outline-offset-2 md:hidden"
                    >{{ t('metrics.jumpToMessages') }}</a
                >
            </div>
            <fieldset class="min-w-0 max-w-full rounded-lg border bg-card p-1">
                <legend class="sr-only">{{ t('metrics.period') }}</legend>
                <div class="flex flex-wrap gap-1">
                    <button
                        v-for="range in ranges"
                        :key="range.days"
                        type="button"
                        :aria-pressed="metrics.days === range.days"
                        class="min-h-10 rounded-md px-2.5 text-sm focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
                        :class="
                            metrics.days === range.days
                                ? 'bg-accent font-medium text-accent-foreground'
                                : 'text-muted-foreground hover:bg-muted hover:text-foreground'
                        "
                        @click="emit('rangeChange', range.days)"
                    >
                        {{ t(range.label) }}
                    </button>
                </div>
            </fieldset>
        </div>

        <dl class="grid grid-cols-2 gap-3 xl:grid-cols-4">
            <div
                v-for="card in cards"
                :key="card.label"
                class="min-w-0 rounded-xl border bg-card px-3 py-3 sm:px-5 sm:py-4"
            >
                <dt class="flex items-start justify-between gap-2 text-sm text-muted-foreground">
                    <span>{{ t(card.label) }}</span>
                    <component :is="card.icon" aria-hidden="true" class="mt-0.5 size-4 shrink-0" />
                </dt>
                <dd class="mt-2 text-2xl font-semibold tracking-tight tabular-nums sm:text-3xl">
                    {{ number.format(card.value) }}
                </dd>
            </div>
        </dl>

        <Card class="gap-4 px-4 sm:px-6">
            <div class="grid gap-1">
                <h3 class="font-semibold">{{ t('metrics.activity') }}</h3>
                <p class="text-sm text-muted-foreground">{{ t('metrics.dailyUtc') }}</p>
            </div>

            <div v-if="metrics.received > 0" class="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-2">
                <div class="flex min-w-0 gap-2">
                    <div
                        class="flex shrink-0 flex-col justify-between pb-0.5 text-xs tabular-nums text-muted-foreground"
                        aria-hidden="true"
                    >
                        <span>{{ number.format(plot.max) }}</span>
                        <span>0</span>
                    </div>
                    <svg
                        :viewBox="'0 0 ' + view.width + ' ' + view.height"
                        preserveAspectRatio="none"
                        class="h-28 w-0 min-w-0 flex-1 text-[color:var(--dashboard-chart-ink)] sm:h-40"
                        aria-hidden="true"
                    >
                        <path
                            d="M0 8H900 M0 86H900 M0 163H900"
                            fill="none"
                            stroke="var(--border)"
                            vector-effect="non-scaling-stroke"
                        />
                        <polygon :points="plot.area" fill="currentColor" fill-opacity="0.16" />
                        <polyline
                            :points="plot.points"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            vector-effect="non-scaling-stroke"
                            stroke-linejoin="round"
                        />
                    </svg>
                </div>
                <div
                    data-dashboard-axis
                    class="flex justify-between gap-2 text-xs text-muted-foreground"
                    aria-hidden="true"
                >
                    <span v-for="point in plot.labels" :key="point.day">{{ dayLabel(point.day) }}</span>
                </div>
                <details class="mt-1 border-t pt-2">
                    <summary
                        class="w-fit cursor-pointer rounded text-sm font-medium underline-offset-4 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2"
                    >
                        {{ t('metrics.showData') }}
                    </summary>
                    <div class="mt-2 max-h-56 overflow-y-auto">
                        <table class="w-full text-left text-sm">
                            <caption class="sr-only">
                                {{ t('metrics.dailyUtc') }}
                            </caption>
                            <thead>
                                <tr>
                                    <th scope="col" class="p-2">{{ t('metrics.day') }}</th>
                                    <th scope="col" class="p-2 text-right">{{ t('metrics.received') }}</th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr v-for="point in metrics.activity" :key="point.day" class="border-t">
                                    <td class="p-2"><time :datetime="point.day">{{ dayLabel(point.day) }}</time></td>
                                    <td class="p-2 text-right tabular-nums">{{ number.format(point.count) }}</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </details>
            </div>
            <div
                v-else
                class="grid min-h-28 place-items-center rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground"
            >
                {{ t('metrics.empty') }}
            </div>
        </Card>
    </section>
</template>

<style scoped>
section {
    --dashboard-chart-ink: #3f6245;
}
:global([data-theme='dark']) section {
    --dashboard-chart-ink: #dbf476;
}
@media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme='light'])) section {
        --dashboard-chart-ink: #dbf476;
    }
}
</style>
