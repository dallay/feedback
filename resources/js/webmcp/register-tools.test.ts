import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { registerTools, type WebMCPTool } from './register-tools.ts';

type TestTool = WebMCPTool<never>;

interface RegistrationOptions {
    signal?: AbortSignal;
    exposedTo?: string[];
}

interface TestModelContext {
    registerTool(tool: TestTool, options?: RegistrationOptions): Promise<void>;
}

class FakeModelContext implements TestModelContext {
    readonly registered = new Map<string, TestTool>();
    readonly registrations: { tool: TestTool; options?: RegistrationOptions }[] = [];
    private readonly failedTool?: string;

    constructor(failedTool?: string) {
        this.failedTool = failedTool;
    }

    async registerTool(tool: TestTool, options?: RegistrationOptions): Promise<void> {
        this.registrations.push({ tool, options });

        if (tool.name === this.failedTool) {
            throw new Error('Registration failed');
        }

        if (options?.signal?.aborted) {
            return;
        }

        this.registered.set(tool.name, tool);
        options?.signal?.addEventListener('abort', () => this.registered.delete(tool.name), { once: true });
    }
}

function installModelContext(modelContext: TestModelContext, context: TestContext): void {
    const previousDocument = Object.getOwnPropertyDescriptor(globalThis, 'document');
    Object.defineProperty(globalThis, 'document', {
        configurable: true,
        value: { modelContext } as unknown as Document,
    });

    context.after(() => {
        if (previousDocument) {
            Object.defineProperty(globalThis, 'document', previousDocument);
        } else {
            Reflect.deleteProperty(globalThis, 'document');
        }
    });
}

function makeTool(name: string): TestTool {
    return {
        name,
        description: `Test tool ${name}`,
        inputSchema: { type: 'object' },
        execute: () => name,
    };
}

void test('registers tools for the requested origins and unregisters them on disposal', async (context) => {
    const modelContext = new FakeModelContext();
    installModelContext(modelContext, context);

    const registration = registerTools([makeTool('fill_feedback_form')], {
        exposedTo: ['https://customer.example'],
    });

    assert.deepEqual(await registration.ready, { status: 'registered' });
    assert.deepEqual([...modelContext.registered.keys()], ['fill_feedback_form']);
    assert.deepEqual(modelContext.registrations[0]?.options?.exposedTo, ['https://customer.example']);

    const signal = modelContext.registrations[0]?.options?.signal;
    assert.ok(signal);
    registration.dispose();

    assert.equal(signal.aborted, true);
    assert.equal(modelContext.registered.size, 0);
});

void test('forwards the tool and its execution options unchanged', async (context) => {
    const modelContext = new FakeModelContext();
    installModelContext(modelContext, context);

    const tool: TestTool = {
        ...makeTool('signal_aware'),
        execute: (_input, { signal }) => signal.aborted,
    };
    const registration = registerTools([tool]);
    assert.deepEqual(await registration.ready, { status: 'registered' });

    const registeredTool = modelContext.registered.get(tool.name);
    assert.equal(registeredTool, tool);
    const controller = new AbortController();
    assert.equal(registeredTool.execute(undefined as never, { signal: controller.signal }), false);
    controller.abort();
    assert.equal(registeredTool.execute(undefined as never, { signal: controller.signal }), true);
});

void test('rolls back earlier tools when a later tool fails to register', async (context) => {
    const modelContext = new FakeModelContext('second');
    installModelContext(modelContext, context);

    const registration = registerTools([makeTool('first'), makeTool('second')]);

    assert.deepEqual(await registration.ready, { status: 'failed' });
    assert.equal(modelContext.registered.size, 0);
    assert.equal(modelContext.registrations[0]?.options?.signal?.aborted, true);
});

void test('uses a no-op fallback when WebMCP is unavailable', async (context) => {
    const previousDocument = Object.getOwnPropertyDescriptor(globalThis, 'document');
    Reflect.deleteProperty(globalThis, 'document');
    context.after(() => {
        if (previousDocument) {
            Object.defineProperty(globalThis, 'document', previousDocument);
        }
    });

    const registration = registerTools([makeTool('fill_feedback_form')]);

    assert.deepEqual(await registration.ready, { status: 'unsupported' });
    assert.doesNotThrow(() => registration.dispose());
});
