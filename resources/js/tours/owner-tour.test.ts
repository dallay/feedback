import assert from 'node:assert/strict';
import test from 'node:test';
import { translate } from '../i18n.ts';
import {
    createOwnerTourCoordinator,
    getAvailableOwnerTourStepsForPath,
    getOwnerTourStepsForPath,
    OWNER_TOUR_AUTOSTART_KEY,
    OWNER_TOUR_PROGRESS_KEY,
    OWNER_TOUR_STEPS,
    type OwnerTourFallbackState,
    type OwnerTourStorage,
} from './owner-tour.ts';

class MemoryStorage implements OwnerTourStorage {
    #values = new Map<string, string>();

    getItem(key: string): string | null {
        return this.#values.get(key) ?? null;
    }

    setItem(key: string, value: string): void {
        this.#values.set(key, value);
    }

    removeItem(key: string): void {
        this.#values.delete(key);
    }
}

function createFallbackState(): OwnerTourFallbackState {
    return { automaticStartAttempted: false, pendingStepId: null };
}

test('returns only the tour steps for the current route, including dynamic detail routes', () => {
    assert.deepEqual(
        OWNER_TOUR_STEPS.map(({ id }) => id),
        ['dashboard-inbox', 'projects-list', 'project-setup', 'project-feedback', 'feedback-detail'],
    );
    assert.deepEqual(
        getOwnerTourStepsForPath('/projects/14?status=new').map(({ id }) => id),
        ['project-setup', 'project-feedback'],
    );
    assert.deepEqual(
        getOwnerTourStepsForPath('/projects/14/feedback/8').map(({ id }) => id),
        ['feedback-detail'],
    );
    assert.deepEqual(getOwnerTourStepsForPath('/projects/not-a-number'), []);
    assert.deepEqual(getOwnerTourStepsForPath('/projects'), [
        { id: 'projects-list', route: '/projects', selector: '[data-tour="projects-list"]' },
    ]);
});

test('matches tour routes inside an explicitly selected workspace', () => {
    assert.deepEqual(
        getOwnerTourStepsForPath('/w/margindrop/dashboard').map(({ id }) => id),
        ['dashboard-inbox'],
    );
    assert.deepEqual(
        getOwnerTourStepsForPath('/w/margindrop/projects/14').map(({ id }) => id),
        ['project-setup', 'project-feedback'],
    );
    assert.deepEqual(
        getOwnerTourStepsForPath('/w/margindrop/projects/14/feedback/8').map(({ id }) => id),
        ['feedback-detail'],
    );

    const navigations: string[] = [];
    const coordinator = createOwnerTourCoordinator({
        localStorage: new MemoryStorage(),
        sessionStorage: new MemoryStorage(),
        navigate: (href) => navigations.push(href),
        fallbackState: createFallbackState(),
    });

    assert.equal(coordinator.navigateToStep('project-setup', '/w/margindrop/projects/14'), true);
    assert.deepEqual(navigations, ['/w/margindrop/projects/14']);
});

test('omits route steps when their page targets do not exist', () => {
    const availableSteps = getAvailableOwnerTourStepsForPath(
        '/projects/14',
        (selector) => selector === '[data-tour="project-setup"]',
    );

    assert.deepEqual(
        availableSteps.map(({ id }) => id),
        ['project-setup'],
    );
    assert.deepEqual(
        getAvailableOwnerTourStepsForPath('/projects/14/feedback/8', () => false),
        [],
    );
});

test('starts automatically once and persists the attempt in local storage', () => {
    const localStorage = new MemoryStorage();
    const coordinator = createOwnerTourCoordinator({
        localStorage,
        sessionStorage: new MemoryStorage(),
        navigate: () => undefined,
        fallbackState: createFallbackState(),
    });

    assert.equal(coordinator.shouldStartAutomatically(), true);
    assert.equal(localStorage.getItem(OWNER_TOUR_AUTOSTART_KEY), 'true');
    assert.equal(coordinator.shouldStartAutomatically(), false);
});

test('stores a requested start step without navigating when the current page can show it', () => {
    const sessionStorage = new MemoryStorage();
    const navigations: string[] = [];
    const coordinator = createOwnerTourCoordinator({
        localStorage: new MemoryStorage(),
        sessionStorage,
        navigate: (href) => navigations.push(href),
        fallbackState: createFallbackState(),
    });

    assert.equal(coordinator.saveProgress('dashboard-inbox'), true);
    assert.equal(sessionStorage.getItem(OWNER_TOUR_PROGRESS_KEY), 'dashboard-inbox');
    assert.equal(coordinator.resume('/dashboard')?.id, 'dashboard-inbox');
    assert.deepEqual(navigations, []);
});

test('persists the next step before navigation and resumes it on the destination route', () => {
    const sessionStorage = new MemoryStorage();
    const navigations: string[] = [];
    const fallbackState = createFallbackState();
    const coordinator = createOwnerTourCoordinator({
        localStorage: new MemoryStorage(),
        sessionStorage,
        navigate: (href) => navigations.push(href),
        fallbackState,
    });

    coordinator.navigateToStep('project-setup', '/projects/14');

    assert.equal(sessionStorage.getItem(OWNER_TOUR_PROGRESS_KEY), 'project-setup');
    assert.deepEqual(navigations, ['/projects/14']);

    const nextPageCoordinator = createOwnerTourCoordinator({
        localStorage: new MemoryStorage(),
        sessionStorage,
        navigate: () => undefined,
        fallbackState: createFallbackState(),
    });

    assert.equal(nextPageCoordinator.resume('/projects/14')?.id, 'project-setup');
    assert.equal(nextPageCoordinator.resume('/dashboard'), null);
});

test('clears pending progress when the tour ends', () => {
    const sessionStorage = new MemoryStorage();
    const coordinator = createOwnerTourCoordinator({
        localStorage: new MemoryStorage(),
        sessionStorage,
        navigate: () => undefined,
        fallbackState: createFallbackState(),
    });

    coordinator.navigateToStep('feedback-detail', '/projects/14/feedback/8');
    coordinator.finish();

    assert.equal(sessionStorage.getItem(OWNER_TOUR_PROGRESS_KEY), null);
    assert.equal(coordinator.resume('/projects/14/feedback/8'), null);
});

test('keeps auto-start and route progress safe for the current session when storage throws', () => {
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
    const fallbackState = createFallbackState();
    const firstPageCoordinator = createOwnerTourCoordinator({
        localStorage: unavailableStorage,
        sessionStorage: unavailableStorage,
        navigate: () => undefined,
        fallbackState,
    });

    assert.equal(firstPageCoordinator.shouldStartAutomatically(), true);
    firstPageCoordinator.navigateToStep('project-setup', '/projects/14');

    const nextPageCoordinator = createOwnerTourCoordinator({
        localStorage: unavailableStorage,
        sessionStorage: unavailableStorage,
        navigate: () => undefined,
        fallbackState,
    });

    assert.equal(nextPageCoordinator.shouldStartAutomatically(), false);
    assert.equal(nextPageCoordinator.resume('/projects/14')?.id, 'project-setup');
});

test('provides guided-tour controls and descriptions in English and Spanish', () => {
    const tourMessages = [
        'tour.start',
        'tour.progress',
        'tour.next',
        'tour.previous',
        'tour.done',
        'tour.close',
        'tour.dashboard.title',
        'tour.dashboard.description',
        'tour.projects.title',
        'tour.projects.description',
        'tour.projectSetup.title',
        'tour.projectSetup.description',
        'tour.projectFeedback.title',
        'tour.projectFeedback.description',
        'tour.feedbackDetail.title',
        'tour.feedbackDetail.description',
    ] as const;

    for (const key of tourMessages) {
        assert.ok(translate(key, 'en').trim().length > 0);
        assert.ok(translate(key, 'es').trim().length > 0);
    }

    assert.notEqual(translate('tour.start', 'en'), translate('tour.start', 'es'));
});
