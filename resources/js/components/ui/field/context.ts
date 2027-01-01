import {
    computed,
    inject,
    onScopeDispose,
    provide,
    readonly,
    ref,
    useId,
    watch,
    type ComputedRef,
    type InjectionKey,
    type Ref,
} from 'vue';

export interface FieldContext {
    errorIds: Readonly<Ref<readonly string[]>>;
    descriptionIds: Readonly<Ref<readonly string[]>>;
    registerError: (id: string) => void;
    unregisterError: (id: string) => void;
    registerDescription: (id: string) => void;
    unregisterDescription: (id: string) => void;
}

export const FIELD_CONTEXT_KEY: InjectionKey<FieldContext> = Symbol('field-context');

function addId(list: Ref<string[]>, id: string): void {
    const trimmed = id.trim();
    if (!trimmed) {
        return;
    }

    list.value = [...list.value, trimmed];
}

function removeId(list: Ref<string[]>, id: string): void {
    const trimmed = id.trim();
    if (!trimmed) {
        return;
    }

    const index = list.value.indexOf(trimmed);
    if (index === -1) {
        return;
    }

    list.value = [...list.value.slice(0, index), ...list.value.slice(index + 1)];
}

export function provideFieldContext(): FieldContext {
    const errorIds = ref<string[]>([]);
    const descriptionIds = ref<string[]>([]);

    const context: FieldContext = {
        errorIds: readonly(errorIds),
        descriptionIds: readonly(descriptionIds),
        registerError: (id) => addId(errorIds, id),
        unregisterError: (id) => removeId(errorIds, id),
        registerDescription: (id) => addId(descriptionIds, id),
        unregisterDescription: (id) => removeId(descriptionIds, id),
    };

    provide(FIELD_CONTEXT_KEY, context);

    return context;
}

export function useFieldContext(): FieldContext | null {
    return inject(FIELD_CONTEXT_KEY, null);
}

export function mergeDescribedBy(
    errorIds: readonly string[],
    descriptionIds: readonly string[],
    explicit?: string,
): string | undefined {
    const tokens = new Set<string>();

    for (const id of errorIds) {
        const trimmed = id.trim();
        if (trimmed) {
            tokens.add(trimmed);
        }
    }

    for (const id of descriptionIds) {
        const trimmed = id.trim();
        if (trimmed) {
            tokens.add(trimmed);
        }
    }

    if (explicit) {
        for (const token of explicit.split(/\s+/)) {
            if (token) {
                tokens.add(token);
            }
        }
    }

    return tokens.size > 0 ? Array.from(tokens).join(' ') : undefined;
}

export function useFieldDescribedBy(explicit: () => string | undefined): ComputedRef<string | undefined> {
    const fieldContext = useFieldContext();

    return computed(() =>
        mergeDescribedBy(fieldContext?.errorIds.value ?? [], fieldContext?.descriptionIds.value ?? [], explicit()),
    );
}

export function useFieldRegistration(
    kind: 'error' | 'description',
    explicitId: () => string | undefined,
    isActive: () => boolean = () => true,
): ComputedRef<string> {
    const fieldContext = useFieldContext();
    const fallbackId = useId();
    const resolvedId = computed(() => {
        const candidate = explicitId()?.trim();
        return candidate ? candidate : fallbackId;
    });

    if (fieldContext) {
        const register = kind === 'error' ? fieldContext.registerError : fieldContext.registerDescription;
        const unregister = kind === 'error' ? fieldContext.unregisterError : fieldContext.unregisterDescription;
        let registeredId: string | null = null;

        const sync = (id: string, active: boolean): void => {
            const nextId = active ? id : null;
            if (registeredId === nextId) {
                return;
            }

            if (registeredId) {
                unregister(registeredId);
            }

            registeredId = nextId;

            if (registeredId) {
                register(registeredId);
            }
        };

        watch(
            [resolvedId, isActive],
            ([id, active]) => {
                sync(id, active);
            },
            { immediate: true },
        );

        onScopeDispose(() => {
            if (registeredId) {
                unregister(registeredId);
                registeredId = null;
            }
        });
    }

    return resolvedId;
}
