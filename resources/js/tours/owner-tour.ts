export interface OwnerTourStorage {
    getItem(key: string): string | null;

    setItem(key: string, value: string): void;

    removeItem(key: string): void;
}

export interface OwnerTourFallbackState {
    automaticStartAttempted: boolean;
    pendingStepId: string | null;
}

const steps = [
    { id: 'dashboard-inbox', route: '/dashboard', selector: '[data-tour="dashboard-inbox"]' },
    { id: 'projects-list', route: '/projects', selector: '[data-tour="projects-list"]' },
    { id: 'project-setup', route: '/projects/:projectId', selector: '[data-tour="project-setup"]' },
    {
        id: 'project-feedback',
        route: '/projects/:projectId',
        selector: '[data-tour="project-feedback"]',
    },
    {
        id: 'feedback-detail',
        route: '/projects/:projectId/feedback/:feedbackId',
        selector: '[data-tour="feedback-detail"]',
    },
] as const;

export type OwnerTourStep = (typeof steps)[number];
export type OwnerTourStepId = OwnerTourStep['id'];

export const OWNER_TOUR_STEPS: readonly OwnerTourStep[] = steps;
export const OWNER_TOUR_AUTOSTART_KEY = 'feedback.owner-tour.auto-started';
export const OWNER_TOUR_PROGRESS_KEY = 'feedback.owner-tour.pending-step';

export interface OwnerTourCoordinatorOptions {
    localStorage: OwnerTourStorage;
    sessionStorage: OwnerTourStorage;
    navigate: (href: string) => void;
    fallbackState?: OwnerTourFallbackState;
}

const defaultFallbackState: OwnerTourFallbackState = {
    automaticStartAttempted: false,
    pendingStepId: null,
};

export function getOwnerTourStepsForPath(path: string): readonly OwnerTourStep[] {
    const pathname = normalizePath(path);

    return OWNER_TOUR_STEPS.filter((step) => routeMatches(step.route, pathname));
}

export function getAvailableOwnerTourStepsForPath(
    path: string,
    targetExists: (selector: string) => boolean,
): readonly OwnerTourStep[] {
    return getOwnerTourStepsForPath(path).filter((step) => targetExists(step.selector));
}

export function createOwnerTourCoordinator({
    localStorage,
    sessionStorage,
    navigate,
    fallbackState = defaultFallbackState,
}: OwnerTourCoordinatorOptions) {
    function shouldStartAutomatically(): boolean {
        if (fallbackState.automaticStartAttempted) {
            return false;
        }

        try {
            if (localStorage.getItem(OWNER_TOUR_AUTOSTART_KEY) !== null) {
                fallbackState.automaticStartAttempted = true;
                return false;
            }

            localStorage.setItem(OWNER_TOUR_AUTOSTART_KEY, 'true');
            fallbackState.automaticStartAttempted = true;
            return true;
        } catch {
            fallbackState.automaticStartAttempted = true;
            return true;
        }
    }

    function navigateToStep(stepId: OwnerTourStepId, href: string): boolean {
        const step = OWNER_TOUR_STEPS.find((item) => item.id === stepId);

        if (!step || !routeMatches(step.route, normalizePath(href)) || !saveProgress(stepId)) {
            return false;
        }

        navigate(href);
        return true;
    }

    function saveProgress(stepId: OwnerTourStepId): boolean {
        if (!OWNER_TOUR_STEPS.some((step) => step.id === stepId)) {
            return false;
        }

        fallbackState.pendingStepId = stepId;

        try {
            sessionStorage.setItem(OWNER_TOUR_PROGRESS_KEY, stepId);
        } catch {
            // Keep the pending step in memory for the current browser session.
        }

        return true;
    }

    function resume(path: string): OwnerTourStep | null {
        let stepId: string | null;

        try {
            stepId = sessionStorage.getItem(OWNER_TOUR_PROGRESS_KEY);
        } catch {
            stepId = fallbackState.pendingStepId;
        }

        if (!stepId) {
            return null;
        }

        const step = OWNER_TOUR_STEPS.find((item) => item.id === stepId);

        return step && routeMatches(step.route, normalizePath(path)) ? step : null;
    }

    function finish(): void {
        fallbackState.pendingStepId = null;

        try {
            sessionStorage.removeItem(OWNER_TOUR_PROGRESS_KEY);
        } catch {
            // Clearing the in-memory fallback is sufficient when storage is unavailable.
        }
    }

    return { shouldStartAutomatically, saveProgress, navigateToStep, resume, finish };
}

function normalizePath(path: string): string {
    let pathname = path;

    try {
        pathname = new URL(path, 'https://owner-tour.invalid').pathname;
    } catch {
        pathname = path.split(/[?#]/, 1)[0] ?? '/';
    }

    const segments = pathname.split('/').filter(Boolean);

    if (segments[0] === 'w' && segments.length > 1) {
        segments.splice(0, 2);
    }

    return `/${segments.join('/')}`;
}

function routeMatches(route: string, pathname: string): boolean {
    const routeSegments = route.split('/').filter(Boolean);
    const pathSegments = pathname.split('/').filter(Boolean);

    return (
        routeSegments.length === pathSegments.length &&
        routeSegments.every((segment, index) => {
            const pathSegment = pathSegments[index];

            return segment.startsWith(':') ? isNumericPathSegment(pathSegment) : segment === pathSegment;
        })
    );
}

function isNumericPathSegment(segment: string): boolean {
    return segment.length > 0 && [...segment].every((character) => character >= '0' && character <= '9');
}
