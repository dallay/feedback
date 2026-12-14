import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { runInNewContext } from 'node:vm';
import { createThemePreference, THEME_STORAGE_KEY } from './theme.ts';

class MemoryStorage {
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

interface TestStorage {
    getItem(key: string): string | null;

    setItem(key: string, value: string): void;

    removeItem(key: string): void;
}

class FakeClassList {
    #tokens = new Set<string>();

    toggle(token: string, force?: boolean): boolean {
        const shouldAdd = force ?? !this.#tokens.has(token);

        if (shouldAdd) {
            this.#tokens.add(token);
        } else {
            this.#tokens.delete(token);
        }

        return shouldAdd;
    }

    contains(token: string): boolean {
        return this.#tokens.has(token);
    }
}

class FakeSystemPreference extends EventTarget {
    matches: boolean;

    constructor(matches: boolean) {
        super();
        this.matches = matches;
    }

    setMatches(matches: boolean): void {
        this.matches = matches;
        this.dispatchEvent(Object.assign(new Event('change'), { matches }));
    }
}

function createThemeFixture(systemPrefersDark: boolean, storage: TestStorage = new MemoryStorage()) {
    const root = { classList: new FakeClassList(), dataset: {} as { theme?: string } };
    const colorSchemeMeta = { content: 'light dark' };
    const systemPreference = new FakeSystemPreference(systemPrefersDark);
    const storageEvents = new EventTarget();
    const theme = createThemePreference({
        storage,
        root,
        colorSchemeMeta,
        systemPreference,
        storageEvents,
    });

    return { theme, storage, root, colorSchemeMeta, systemPreference, storageEvents };
}

function dispatchStorageChange(target: EventTarget, key: string | null, newValue: string | null): void {
    target.dispatchEvent(Object.assign(new Event('storage'), { key, newValue }));
}

async function runThemeBootstrap(
    pageComponent: string | undefined,
    savedMode: string | null,
    systemPrefersDark: boolean,
) {
    const appTemplate = await readFile(new URL('../views/app.html', import.meta.url), 'utf8');
    const script = appTemplate.match(/<script>\s*([\s\S]*?)\s*<\/script>/)?.[1];
    const root = {
        classList: new FakeClassList(),
        dataset: { pageComponent } as { theme?: string; pageComponent?: string },
    };
    const colorSchemeMeta = { content: 'light dark' };

    assert.ok(script);
    runInNewContext(script, {
        window: {
            localStorage: { getItem: () => savedMode },
            matchMedia: () => ({ matches: systemPrefersDark }),
        },
        document: {
            documentElement: root,
            querySelector: () => colorSchemeMeta,
        },
    });

    return { root, colorSchemeMeta };
}

void test('system follows the operating system until a saved theme is selected', () => {
    const { theme, storage, root, colorSchemeMeta, systemPreference } = createThemeFixture(true);

    assert.equal(theme.mode.value, 'system');
    assert.equal(theme.resolved.value, 'dark');
    assert.equal(root.classList.contains('dark'), true);
    assert.equal(colorSchemeMeta.content, 'light dark');

    systemPreference.setMatches(false);
    assert.equal(theme.resolved.value, 'light');
    assert.equal(root.classList.contains('dark'), false);

    theme.setMode('dark');
    assert.equal(storage.getItem(THEME_STORAGE_KEY), 'dark');
    assert.equal(colorSchemeMeta.content, 'dark');
    assert.equal(root.dataset.theme, 'dark');
    systemPreference.setMatches(true);
    assert.equal(theme.resolved.value, 'dark');

    theme.setMode('system');
    assert.equal(storage.getItem(THEME_STORAGE_KEY), null);
    assert.equal(colorSchemeMeta.content, 'light dark');
    assert.equal(root.dataset.theme, undefined);
    assert.equal(theme.resolved.value, 'dark');
    theme.dispose();
});

void test('pre-paint bootstrap applies the resolved system theme', async () => {
    const { root, colorSchemeMeta } = await runThemeBootstrap(undefined, null, true);

    assert.equal(root.classList.contains('dark'), true);
    assert.equal(root.dataset.theme, undefined);
    assert.equal(colorSchemeMeta.content, 'light dark');
});

void test('pre-paint bootstrap honors saved light mode over a dark system preference', async () => {
    const { root, colorSchemeMeta } = await runThemeBootstrap(undefined, 'light', true);

    assert.equal(root.classList.contains('dark'), false);
    assert.equal(root.dataset.theme, 'light');
    assert.equal(colorSchemeMeta.content, 'light');
});

void test('pre-paint bootstrap keeps the public widget in light mode', async () => {
    const { root, colorSchemeMeta } = await runThemeBootstrap('Widget', 'dark', true);

    assert.equal(root.classList.contains('dark'), false);
    assert.equal(root.dataset.theme, undefined);
    assert.equal(colorSchemeMeta.content, 'light');
});

void test('syncs valid theme changes from another tab and returns to system after storage is cleared', () => {
    const { theme, root, storageEvents } = createThemeFixture(false);

    dispatchStorageChange(storageEvents, THEME_STORAGE_KEY, 'dark');
    assert.equal(theme.mode.value, 'dark');
    assert.equal(root.classList.contains('dark'), true);

    dispatchStorageChange(storageEvents, 'unrelated.key', 'light');
    assert.equal(theme.mode.value, 'dark');

    dispatchStorageChange(storageEvents, null, null);
    assert.equal(theme.mode.value, 'system');
    assert.equal(theme.resolved.value, 'light');
    assert.equal(root.classList.contains('dark'), false);
    theme.dispose();
});

void test('ignores unsupported stored values and remains usable when storage is unavailable', () => {
    const invalidStorage = new MemoryStorage();
    invalidStorage.setItem(THEME_STORAGE_KEY, 'sepia');
    const invalidPreference = createThemeFixture(true, invalidStorage);

    assert.equal(invalidPreference.theme.mode.value, 'system');
    assert.equal(invalidPreference.theme.resolved.value, 'dark');
    invalidPreference.theme.dispose();

    const unavailableStorage: TestStorage = {
        getItem() {
            throw new Error('Storage unavailable');
        },
        setItem() {
            throw new Error('Storage unavailable');
        },
        removeItem() {
            throw new Error('Storage unavailable');
        },
    };
    const unavailablePreference = createThemeFixture(true, unavailableStorage);

    assert.equal(unavailablePreference.theme.mode.value, 'system');
    unavailablePreference.theme.setMode('light');
    assert.equal(unavailablePreference.theme.resolved.value, 'light');
    unavailablePreference.theme.dispose();
});
