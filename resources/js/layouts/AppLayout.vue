<script lang="ts" setup>
import { Head, router, usePage } from '@inertiajs/vue3';
import { driver, type Driver, type PopoverDOM } from 'driver.js';
import 'driver.js/dist/driver.css';
import { computed, nextTick, onBeforeUnmount, onMounted } from 'vue';
import AppSidebar from '@/components/AppSidebar.vue';
import { Button } from '@/components/ui/button';
import LanguageMenu from '@/components/LanguageMenu.vue';
import ThemeSwitcher from '@/components/ThemeSwitcher.vue';
import { t, type TranslationKey } from '@/i18n';
import { projectTabHref } from '@/lib/project-tabs';
import {
    createOwnerTourCoordinator,
    getAvailableOwnerTourStepsForPath,
    getOwnerTourStepsForPath,
    OWNER_TOUR_STEPS,
    type OwnerTourStep,
    type OwnerTourStepId,
    type OwnerTourStorage,
} from '@/tours/owner-tour';
import { useWorkspacePath } from '@/workspaces/paths';

defineProps<{
    title: string;
    description?: string;
}>();

const page = usePage();
const workspacePath = useWorkspacePath();
const choosingWorkspace = computed(() => ['Workspaces/Index', 'Workspaces/Create'].includes(page.component));
const unavailableStorage: OwnerTourStorage = {
    getItem: () => {
        throw new Error('Storage unavailable');
    },
    setItem: () => {
        throw new Error('Storage unavailable');
    },
    removeItem: () => {
        throw new Error('Storage unavailable');
    },
};

function browserStorage(name: 'localStorage' | 'sessionStorage'): OwnerTourStorage {
    if (typeof window === 'undefined') {
        return unavailableStorage;
    }

    try {
        return window[name];
    } catch {
        return unavailableStorage;
    }
}

const ownerTour = createOwnerTourCoordinator({
    localStorage: browserStorage('localStorage'),
    sessionStorage: browserStorage('sessionStorage'),
    navigate: (href) =>
        router.visit(href, {
            onCancel: handleTourNavigationFailure,
            onError: handleTourNavigationFailure,
            onHttpException: handleTourNavigationFailure,
            onNetworkError: handleTourNavigationFailure,
        }),
});

let driverInstance: Driver | null = null;
let isTourNavigation = false;
let isLayoutUnmounting = false;
let responsivePopover: HTMLElement | null = null;
let responsivePopoverResizeHandler: (() => void) | null = null;

function constrainTourPopover(popover: PopoverDOM): void {
    if (responsivePopover !== popover.wrapper) {
        removeTourPopoverResizeHandler();
        responsivePopover = popover.wrapper;
        responsivePopoverResizeHandler = () => {
            const { left, width } = popover.wrapper.getBoundingClientRect();
            const margin = 12;
            const maxLeft = Math.max(margin, document.documentElement.clientWidth - width - margin);
            const constrainedLeft = Math.min(Math.max(left, margin), maxLeft);

            popover.wrapper.style.left = `${constrainedLeft}px`;
        };
        window.addEventListener('resize', responsivePopoverResizeHandler);
    }

    responsivePopoverResizeHandler?.();
}

function removeTourPopoverResizeHandler(): void {
    if (responsivePopoverResizeHandler) {
        window.removeEventListener('resize', responsivePopoverResizeHandler);
        responsivePopoverResizeHandler = null;
        responsivePopover = null;
    }
}

function handleTourNavigationFailure(): void {
    isTourNavigation = false;
    ownerTour.finish();
    driverInstance?.destroy();
}

const tourCopy: Record<OwnerTourStepId, { title: TranslationKey; description: TranslationKey }> = {
    'dashboard-inbox': { title: 'tour.dashboard.title', description: 'tour.dashboard.description' },
    'projects-list': { title: 'tour.projects.title', description: 'tour.projects.description' },
    'project-setup': { title: 'tour.projectSetup.title', description: 'tour.projectSetup.description' },
    'project-feedback': {
        title: 'tour.projectFeedback.title',
        description: 'tour.projectFeedback.description',
    },
    'feedback-detail': {
        title: 'tour.feedbackDetail.title',
        description: 'tour.feedbackDetail.description',
    },
};

function pageSteps(): readonly OwnerTourStep[] {
    return getAvailableOwnerTourStepsForPath(page.url, (selector) => document.querySelector(selector) !== null);
}

function findHrefForStep(containerSelector: string, stepId: OwnerTourStepId): string | null {
    const container = document.querySelector(containerSelector);

    if (!container) {
        return null;
    }

    const link = Array.from(container.querySelectorAll<HTMLAnchorElement>('a[href]')).find((anchor) => {
        const href = anchor.getAttribute('href');

        return href !== null && getOwnerTourStepsForPath(href).some((step) => step.id === stepId);
    });

    return link?.getAttribute('href') ?? null;
}

function nextDestination(stepId: OwnerTourStepId): {
    stepId: OwnerTourStepId;
    href: string;
} | null {
    if (stepId === 'dashboard-inbox') {
        return { stepId: 'projects-list', href: workspacePath('/projects') };
    }

    if (stepId === 'projects-list') {
        const href = findHrefForStep('[data-tour="projects-list"]', 'project-setup');

        return href ? { stepId: 'project-setup', href: projectTabHref(href, 'installation') } : null;
    }

    if (stepId === 'project-setup' && document.querySelector('[data-project-feedback-available]')) {
        return { stepId: 'project-feedback', href: projectTabHref(page.url, 'feedback') };
    }

    if (stepId === 'project-feedback') {
        const href = findHrefForStep('[data-tour="project-feedback"]', 'feedback-detail');

        return href ? { stepId: 'feedback-detail', href } : null;
    }

    return null;
}

function previousDestination(stepId: OwnerTourStepId): {
    stepId: OwnerTourStepId;
    href: string;
} | null {
    if (stepId === 'projects-list') {
        return { stepId: 'dashboard-inbox', href: workspacePath('/dashboard') };
    }

    if (stepId === 'project-setup') {
        return { stepId: 'projects-list', href: workspacePath('/projects') };
    }

    if (stepId === 'project-feedback') {
        return { stepId: 'project-setup', href: projectTabHref(page.url, 'installation') };
    }

    if (stepId === 'feedback-detail') {
        const link = Array.from(document.querySelectorAll<HTMLAnchorElement>('a[href]')).find((anchor) => {
            const href = anchor.getAttribute('href');

            return href !== null && getOwnerTourStepsForPath(href).some((step) => step.id === 'project-feedback');
        });
        const href = link?.getAttribute('href');

        return href ? { stepId: 'project-feedback', href } : null;
    }

    return null;
}

function visitTourDestination(destination: { stepId: OwnerTourStepId; href: string }): boolean {
    isTourNavigation = true;

    if (ownerTour.navigateToStep(destination.stepId, destination.href)) {
        return true;
    }

    isTourNavigation = false;
    return false;
}

function advanceTour(instance: Driver, steps: readonly OwnerTourStep[]): void {
    if (instance.hasNextStep()) {
        instance.moveNext();
        return;
    }

    const activeIndex = instance.getActiveIndex();
    const activeStep = activeIndex === undefined ? undefined : steps[activeIndex];
    const destination = activeStep ? nextDestination(activeStep.id) : null;

    if (destination && visitTourDestination(destination)) {
        return;
    }

    ownerTour.finish();
    instance.destroy();
}

function retreatTour(instance: Driver, steps: readonly OwnerTourStep[]): void {
    if (instance.hasPreviousStep()) {
        instance.movePrevious();
        return;
    }

    const activeIndex = instance.getActiveIndex();
    const activeStep = activeIndex === undefined ? undefined : steps[activeIndex];
    const destination = activeStep ? previousDestination(activeStep.id) : null;

    if (destination && visitTourDestination(destination)) {
        return;
    }

    if (!destination) {
        instance.movePrevious();
    }
}

function startTour(step: OwnerTourStep): void {
    const steps = pageSteps();
    const startIndex = steps.findIndex((item) => item.id === step.id);

    if (startIndex < 0) {
        ownerTour.finish();
        return;
    }

    const lastStep = steps.at(-1);

    if (!lastStep) {
        ownerTour.finish();
        return;
    }

    let instance: Driver;
    instance = driver({
        steps: steps.map((item) => ({
            element: item.selector,
            popover: {
                title: t(tourCopy[item.id].title),
                description: t(tourCopy[item.id].description),
            },
        })),
        showProgress: true,
        progressText: t('tour.progress'),
        nextBtnText: t('tour.next'),
        prevBtnText: t('tour.previous'),
        doneBtnText: nextDestination(lastStep.id) ? t('tour.next') : t('tour.done'),
        closeBtnLabel: t('tour.close'),
        popoverClass: 'owner-tour-popover',
        allowClose: true,
        allowScroll: true,
        allowKeyboardControl: true,
        allowPageInteraction: false,
        disableActiveInteraction: true,
        overlayClickBehavior: 'close',
        skipMissingElement: true,
        focus: 'popover',
        onPopoverRender: (popover) => {
            const active = steps[instance.getActiveIndex() ?? startIndex];
            if (active && !instance.hasPreviousStep() && previousDestination(active.id)) {
                popover.previousButton.disabled = false;
                popover.previousButton.removeAttribute('aria-disabled');
                popover.previousButton.classList.remove('driver-popover-btn-disabled');
            }
        },
        onPopoverPositioned: constrainTourPopover,
        onNextClick: (_element, _step, { driver: activeDriver }) => advanceTour(activeDriver, steps),
        onDoneClick: (_element, _step, { driver: activeDriver }) => advanceTour(activeDriver, steps),
        onPrevClick: (_element, _step, { driver: activeDriver }) => retreatTour(activeDriver, steps),
        onDestroyed: () => {
            const routeTransition = isTourNavigation && isLayoutUnmounting;
            removeTourPopoverResizeHandler();

            if (!routeTransition) {
                ownerTour.finish();

                if (!isLayoutUnmounting) {
                    restoreTourFocus();
                }
            }

            if (driverInstance === instance) {
                driverInstance = null;
            }
        },
    });

    driverInstance = instance;
    instance.drive(startIndex);
}

function restoreTourFocus(): void {
    window.requestAnimationFrame(() => {
        const target =
            document.querySelector<HTMLElement>('[data-tour-control="owner-tour"]') ??
            document.querySelector<HTMLElement>('#page-title');

        target?.focus({ preventScroll: true });
    });
}

function startOwnerTour(): void {
    const firstStep = OWNER_TOUR_STEPS.find((step) => step.id === 'dashboard-inbox');

    if (!firstStep) {
        return;
    }

    const currentSteps = pageSteps();

    if (currentSteps.some((step) => step.id === firstStep.id)) {
        if (ownerTour.saveProgress(firstStep.id)) {
            startTour(firstStep);
        }

        return;
    }

    visitTourDestination({ stepId: firstStep.id, href: workspacePath(firstStep.route) });
}

onMounted(async () => {
    await nextTick();
    const pendingStep = ownerTour.resume(page.url);

    if (pendingStep) {
        startTour(pendingStep);
        return;
    }

    if (choosingWorkspace.value) {
        return;
    }

    if (ownerTour.shouldStartAutomatically()) {
        startOwnerTour();
    }
});

onBeforeUnmount(() => {
    isLayoutUnmounting = true;
    if (!isTourNavigation) {
        ownerTour.finish();
    }

    driverInstance?.destroy();
    driverInstance = null;
});
</script>

<template>
    <Head :title="title" />
    <div class="min-h-screen bg-muted/30 text-foreground md:grid md:grid-cols-[16rem_minmax(0,1fr)]">
        <a
            class="sr-only min-h-11 focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-md focus:bg-background focus:px-4 focus:py-2 focus:text-foreground focus:shadow-md focus:outline-2 focus:outline-offset-2 focus:outline-ring"
            href="#page-title"
        >
            {{ t('nav.skipToContent') }}
        </a>
        <AppSidebar />
        <div class="min-w-0">
            <header class="border-b bg-background">
                <div
                    class="mx-auto flex w-full max-w-(--breakpoint-2xl) flex-col gap-2.5 px-4 py-3 sm:px-6 lg:flex-row lg:items-center lg:justify-between"
                >
                    <div class="flex min-w-0 flex-col gap-1">
                        <h1 id="page-title" class="break-words text-2xl font-semibold tracking-tight" tabindex="-1">
                            {{ title }}
                        </h1>
                        <p v-if="description" class="max-w-3xl text-sm text-muted-foreground">{{ description }}</p>
                    </div>
                    <div class="flex flex-wrap items-center gap-2">
                        <LanguageMenu />
                        <ThemeSwitcher />
                        <Button
                            v-if="!choosingWorkspace"
                            data-tour-control="owner-tour"
                            size="sm"
                            variant="outline"
                            @click="startOwnerTour"
                        >
                            {{ t('tour.start') }}
                        </Button>
                    </div>
                </div>
            </header>
            <main class="mx-auto flex w-full max-w-(--breakpoint-2xl) flex-col gap-5 px-4 py-4 sm:px-6 sm:py-5">
                <slot />
            </main>
        </div>
    </div>
</template>
