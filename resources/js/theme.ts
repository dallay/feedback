import { computed, ref, shallowRef, type ComputedRef } from 'vue';

export type ThemeMode = 'light' | 'dark' | 'system';
export type ResolvedTheme = Exclude<ThemeMode, 'system'>;

export const THEME_STORAGE_KEY = 'feedback.theme';

interface ThemeStorage {
    getItem(key: string): string | null;

    setItem(key: string, value: string): void;

    removeItem(key: string): void;
}

interface ThemeRoot {
    classList: {
        toggle(token: string, force?: boolean): boolean;
    };
    dataset: {
        theme?: string;
    };
}

interface ThemeSystemPreference extends EventTarget {
    matches: boolean;
}

interface ThemePreferenceEnvironment {
    storage: ThemeStorage;
    root: ThemeRoot;
    colorSchemeMeta: {
        content: string;
    };
    systemPreference: ThemeSystemPreference;
    storageEvents: EventTarget;
}

export interface ThemePreferenceController {
    mode: ComputedRef<ThemeMode>;
    resolved: ComputedRef<ResolvedTheme>;

    setMode(mode: ThemeMode): void;

    dispose(): void;
}

function parseThemeMode(value: unknown): ThemeMode {
    return value === 'light' || value === 'dark' ? value : 'system';
}

function readThemeMode(storage: ThemeStorage): ThemeMode {
    try {
        return parseThemeMode(storage.getItem(THEME_STORAGE_KEY));
    } catch {
        return 'system';
    }
}

function resolveTheme(mode: ThemeMode, systemPrefersDark: boolean): ResolvedTheme {
    if (mode === 'system') {
        return systemPrefersDark ? 'dark' : 'light';
    }

    return mode;
}

function isSystemPreferenceEvent(event: Event): event is Event & { matches: boolean } {
    return 'matches' in event && typeof event.matches === 'boolean';
}

function isStorageEvent(event: Event): event is Event & {
    key: string | null;
    newValue: string | null;
} {
    return (
        'key' in event &&
        (typeof event.key === 'string' || event.key === null) &&
        'newValue' in event &&
        (typeof event.newValue === 'string' || event.newValue === null)
    );
}

export function createThemePreference(environment: ThemePreferenceEnvironment): ThemePreferenceController {
    const storedMode = ref(readThemeMode(environment.storage));
    const systemPrefersDark = ref(environment.systemPreference.matches);
    const mode = computed(() => storedMode.value);
    const resolved = computed(() => resolveTheme(storedMode.value, systemPrefersDark.value));

    function applyTheme(): void {
        environment.root.classList.toggle('dark', resolved.value === 'dark');

        if (storedMode.value === 'system') {
            delete environment.root.dataset.theme;
            environment.colorSchemeMeta.content = 'light dark';
        } else {
            environment.root.dataset.theme = storedMode.value;
            environment.colorSchemeMeta.content = storedMode.value;
        }
    }

    function updateMode(nextMode: ThemeMode, persist: boolean): void {
        storedMode.value = nextMode;

        if (persist) {
            try {
                if (nextMode === 'system') {
                    environment.storage.removeItem(THEME_STORAGE_KEY);
                } else {
                    environment.storage.setItem(THEME_STORAGE_KEY, nextMode);
                }
            } catch {
                // Keep the selected theme for this page when storage is unavailable.
            }
        }

        applyTheme();
    }

    function onSystemPreferenceChange(event: Event): void {
        if (!isSystemPreferenceEvent(event)) {
            return;
        }

        systemPrefersDark.value = event.matches;
        applyTheme();
    }

    function onStorageChange(event: Event): void {
        if (!isStorageEvent(event) || (event.key !== null && event.key !== THEME_STORAGE_KEY)) {
            return;
        }

        updateMode(event.key === null ? 'system' : parseThemeMode(event.newValue), false);
    }

    environment.systemPreference.addEventListener('change', onSystemPreferenceChange);
    environment.storageEvents.addEventListener('storage', onStorageChange);
    applyTheme();

    return {
        mode,
        resolved,
        setMode(nextMode) {
            updateMode(nextMode, true);
        },
        dispose() {
            environment.systemPreference.removeEventListener('change', onSystemPreferenceChange);
            environment.storageEvents.removeEventListener('storage', onStorageChange);
        },
    };
}

const activeThemePreference = shallowRef<ThemePreferenceController | null>(null);

export const themeMode = computed(() => activeThemePreference.value?.mode.value ?? 'system');
export const resolvedTheme = computed(() => activeThemePreference.value?.resolved.value ?? 'light');

export function initializeTheme(): void {
    if (
        typeof window === 'undefined' ||
        typeof document === 'undefined' ||
        document.documentElement.dataset.pageComponent === 'Widget'
    ) {
        return;
    }

    activeThemePreference.value?.dispose();

    activeThemePreference.value = createThemePreference({
        storage: {
            getItem: (key) => window.localStorage.getItem(key),
            setItem: (key, value) => window.localStorage.setItem(key, value),
            removeItem: (key) => window.localStorage.removeItem(key),
        },
        root: document.documentElement,
        colorSchemeMeta: document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]') ?? {
            content: 'light dark',
        },
        systemPreference: window.matchMedia('(prefers-color-scheme: dark)'),
        storageEvents: window,
    });
}

export function setThemeMode(mode: ThemeMode): void {
    activeThemePreference.value?.setMode(mode);
}
