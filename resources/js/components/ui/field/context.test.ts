import assert from 'node:assert/strict';
import test from 'node:test';
import { createRenderer, createSSRApp, defineComponent, h, nextTick, ref } from 'vue';
import { renderToString } from 'vue/server-renderer';
import {
    mergeDescribedBy,
    provideFieldContext,
    useFieldContext,
    useFieldDescribedBy,
    useFieldRegistration,
} from './context.ts';

interface VirtualNode {
    type: string;
    props: Record<string, unknown>;
    children: VirtualNode[];
    parent: VirtualNode | null;
}

function createTestRenderer() {
    const noop = () => {};
    return createRenderer<VirtualNode, VirtualNode>({
        patchProp(el, key, _prev, next) {
            if (next === null || next === undefined) {
                delete el.props[key];
            } else {
                el.props[key] = next;
            }
        },
        insert(child, parent) {
            child.parent = parent;
            parent.children.push(child);
        },
        remove(child) {
            if (child.parent) {
                const idx = child.parent.children.indexOf(child);
                if (idx !== -1) {
                    child.parent.children.splice(idx, 1);
                }
            }
            child.parent = null;
        },
        createElement(type) {
            return { type, props: {}, children: [], parent: null };
        },
        createText(text) {
            return { type: '#text', props: { text }, children: [], parent: null };
        },
        createComment(text) {
            return { type: '#comment', props: { text }, children: [], parent: null };
        },
        setText: noop,
        setElementText: noop,
        parentNode: (node) => node.parent,
        nextSibling: () => null,
    });
}

test('mergeDescribedBy places errors before descriptions and deduplicates explicit tokens', () => {
    assert.equal(mergeDescribedBy([], [], undefined), undefined);
    assert.equal(mergeDescribedBy([], [], '   '), undefined);
    assert.equal(mergeDescribedBy(['panel-width-error'], ['panel-width-help']), 'panel-width-error panel-width-help');
    // Matches Widget.vue explicit error + counter binding without duplicates.
    assert.equal(
        mergeDescribedBy(['feedback-message-error'], [], 'feedback-message-error feedback-message-counter'),
        'feedback-message-error feedback-message-counter',
    );
    // Matches Workspaces/Create.vue explicit help + error binding without duplicates, error first.
    assert.equal(
        mergeDescribedBy(['workspace-slug-error'], [], 'workspace-slug-help workspace-slug-error'),
        'workspace-slug-error workspace-slug-help',
    );
    assert.equal(
        mergeDescribedBy(['  err-1  '], ['desc-1', 'err-1'], '  explicit-1   desc-1  explicit-1 '),
        'err-1 desc-1 explicit-1',
    );
});

test('useFieldDescribedBy works outside Field context and preserves explicit aria-describedby', async () => {
    const StandaloneControl = defineComponent({
        props: {
            ariaDescribedby: { type: String, default: undefined },
        },
        setup(props) {
            const context = useFieldContext();
            const describedBy = useFieldDescribedBy(() => props.ariaDescribedby);
            return () =>
                h('input', {
                    'data-has-context': String(Boolean(context)),
                    'aria-describedby': describedBy.value,
                });
        },
    });

    const withExplicit = await renderToString(
        createSSRApp(StandaloneControl, { ariaDescribedby: 'custom-help custom-help' }),
    );
    assert.match(withExplicit, /data-has-context="false"/);
    assert.match(withExplicit, /aria-describedby="custom-help"/);

    const withoutExplicit = await renderToString(createSSRApp(StandaloneControl));
    assert.match(withoutExplicit, /data-has-context="false"/);
    assert.doesNotMatch(withoutExplicit, /aria-describedby=/);
});

test('useFieldRegistration registers active IDs, cleans up on clear and unmount, and updates dynamic IDs', async () => {
    const errorMounted = ref(true);
    const errorActive = ref(true);
    const errorExplicitId = ref<string | undefined>('err-initial');
    const descriptionExplicitId = ref<string | undefined>('desc-1');

    let observedErrorIds: readonly string[] = [];
    let observedDescriptionIds: readonly string[] = [];
    let controlDescribedBy: { value: string | undefined } | undefined;

    const DescriptionChild = defineComponent({
        setup() {
            const id = useFieldRegistration('description', () => descriptionExplicitId.value);
            return () => h('p', { id: id.value }, 'Help');
        },
    });

    const ErrorChild = defineComponent({
        setup() {
            const id = useFieldRegistration(
                'error',
                () => errorExplicitId.value,
                () => errorActive.value,
            );
            return () => (errorActive.value ? h('div', { id: id.value, role: 'alert' }, 'Error') : null);
        },
    });

    const ControlChild = defineComponent({
        setup() {
            const context = useFieldContext();
            controlDescribedBy = useFieldDescribedBy(() => 'explicit-hint err-initial');
            return () => {
                observedErrorIds = context?.errorIds.value ?? [];
                observedDescriptionIds = context?.descriptionIds.value ?? [];
                return h('input', { 'aria-describedby': controlDescribedBy?.value });
            };
        },
    });

    const FieldHarness = defineComponent({
        setup() {
            provideFieldContext();
            return () => h('div', [h(DescriptionChild), errorMounted.value ? h(ErrorChild) : null, h(ControlChild)]);
        },
    });

    const container: VirtualNode = { type: 'root', props: {}, children: [], parent: null };
    const app = createTestRenderer().createApp(FieldHarness);
    app.mount(container);

    assert.deepEqual(observedErrorIds, ['err-initial']);
    assert.deepEqual(observedDescriptionIds, ['desc-1']);
    assert.equal(controlDescribedBy?.value, 'err-initial desc-1 explicit-hint');

    // Dynamic ID update unregisters old ID and registers new ID.
    errorExplicitId.value = 'err-updated';
    await nextTick();
    assert.equal(controlDescribedBy?.value, 'err-updated desc-1 explicit-hint err-initial');

    // Clearing error content unregisters error ID immediately.
    errorActive.value = false;
    await nextTick();
    assert.equal(controlDescribedBy?.value, 'desc-1 explicit-hint err-initial');

    // Re-activating error re-registers error ID before description ID.
    errorActive.value = true;
    await nextTick();
    assert.equal(controlDescribedBy?.value, 'err-updated desc-1 explicit-hint err-initial');

    // Unmounting the error component (simulating v-if="false") unregisters its ID.
    errorMounted.value = false;
    await nextTick();
    assert.equal(controlDescribedBy?.value, 'desc-1 explicit-hint err-initial');

    app.unmount();
});

test('unmounting a FieldError child removes its ID from Field context', async () => {
    const showError = ref(true);
    let describedByRef: { value: string | undefined } | undefined;

    const ErrorChild = defineComponent({
        setup() {
            const id = useFieldRegistration('error', () => 'ephemeral-error');
            return () => h('div', { id: id.value, role: 'alert' }, 'Required');
        },
    });

    const ControlChild = defineComponent({
        setup() {
            describedByRef = useFieldDescribedBy(() => undefined);
            return () => h('input', { 'aria-describedby': describedByRef?.value });
        },
    });

    const FieldHarness = defineComponent({
        setup() {
            provideFieldContext();
            return () => h('div', [h(ControlChild), showError.value ? h(ErrorChild) : null]);
        },
    });

    const container: VirtualNode = { type: 'root', props: {}, children: [], parent: null };
    const app = createTestRenderer().createApp(FieldHarness);
    app.mount(container);

    assert.equal(describedByRef?.value, 'ephemeral-error');

    showError.value = false;
    await nextTick();
    assert.equal(describedByRef?.value, undefined);

    app.unmount();
});

test('SSR renders deterministic useId fallback IDs that match across independent server renders', async () => {
    const FieldDescriptionStub = defineComponent({
        props: { id: { type: String, default: undefined } },
        setup(props, { slots }) {
            const id = useFieldRegistration('description', () => props.id);
            return () => h('p', { id: id.value, 'data-slot': 'field-description' }, slots.default?.());
        },
    });

    const FieldErrorStub = defineComponent({
        props: {
            id: { type: String, default: undefined },
            active: { type: Boolean, default: true },
        },
        setup(props, { slots }) {
            const id = useFieldRegistration(
                'error',
                () => props.id,
                () => props.active,
            );
            return () => (props.active ? h('div', { id: id.value, role: 'alert' }, slots.default?.()) : null);
        },
    });

    const ControlStub = defineComponent({
        props: { ariaDescribedby: { type: String, default: undefined } },
        setup(props) {
            const describedBy = useFieldDescribedBy(() => props.ariaDescribedby);
            return () => h('input', { id: 'panel-width', 'aria-describedby': describedBy.value });
        },
    });

    const FieldStub = defineComponent({
        setup(_, { slots }) {
            provideFieldContext();
            return () => h('div', { role: 'group' }, slots.default?.());
        },
    });

    const buildApp = () =>
        createSSRApp({
            render: () =>
                h(FieldStub, null, {
                    default: () => [
                        h(FieldErrorStub, null, { default: () => 'Invalid width' }),
                        h(FieldDescriptionStub, null, { default: () => '320 to 520 px' }),
                        h(ControlStub),
                    ],
                }),
        });

    const firstRender = await renderToString(buildApp());
    const secondRender = await renderToString(buildApp());

    assert.equal(firstRender, secondRender);

    const errorIdMatch = firstRender.match(/<div id="([^"]+)" role="alert">Invalid width<\/div>/);
    const descIdMatch = firstRender.match(/<p id="([^"]+)" data-slot="field-description">320 to 520 px<\/p>/);
    const inputMatch = firstRender.match(/<input id="panel-width" aria-describedby="([^"]+)">/);

    assert.ok(errorIdMatch?.[1], 'expected generated error ID in SSR HTML');
    assert.ok(descIdMatch?.[1], 'expected generated description ID in SSR HTML');
    assert.notEqual(errorIdMatch[1], descIdMatch[1]);
    assert.equal(inputMatch?.[1], `${errorIdMatch[1]} ${descIdMatch[1]}`);
});
