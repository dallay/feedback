export type JsonSchema = Readonly<Record<string, unknown>> & { type: 'object' };

export interface WebMCPTool<Input = unknown> {
    name: string;
    description: string;
    inputSchema: JsonSchema;
    annotations?: {
        readOnlyHint?: boolean;
        consequentialHint?: boolean;
        untrustedContentHint?: boolean;
        debugging?: boolean;
    };
    execute: (input: Input, options: { signal: AbortSignal }) => unknown | Promise<unknown>;
}

export interface RegisterToolsOptions {
    exposedTo?: readonly string[];
}

export type RegistrationResult =
    | { status: 'registered' }
    | { status: 'unsupported' }
    | { status: 'failed' }
    | { status: 'cancelled' };

export interface ToolRegistration {
    readonly ready: Promise<RegistrationResult>;
    dispose(): void;
}

interface WebMCPModelContext {
    registerTool(tool: WebMCPTool<never>, options: { signal: AbortSignal; exposedTo?: string[] }): Promise<void> | void;
    waitForToolsUntil?: (promise: Promise<unknown>) => void;
}

interface DocumentWithModelContext extends Document {
    modelContext?: WebMCPModelContext;
}

function currentModelContext(): WebMCPModelContext | undefined {
    if (typeof document === 'undefined') {
        return undefined;
    }

    return (document as DocumentWithModelContext).modelContext;
}

export function registerTools(
    tools: readonly WebMCPTool<never>[],
    options: RegisterToolsOptions = {},
): ToolRegistration {
    const modelContext = currentModelContext();
    if (!modelContext || typeof modelContext.registerTool !== 'function') {
        return {
            ready: Promise.resolve({ status: 'unsupported' }),
            dispose: () => undefined,
        };
    }

    const controller = new AbortController();
    const ready = (async (): Promise<RegistrationResult> => {
        try {
            for (const tool of tools) {
                if (controller.signal.aborted) {
                    return { status: 'cancelled' };
                }

                const registrationOptions =
                    options.exposedTo === undefined
                        ? { signal: controller.signal }
                        : { signal: controller.signal, exposedTo: [...options.exposedTo] };
                await modelContext.registerTool(tool, registrationOptions);
            }

            return controller.signal.aborted ? { status: 'cancelled' } : { status: 'registered' };
        } catch {
            controller.abort();
            return { status: 'failed' };
        }
    })();

    try {
        modelContext.waitForToolsUntil?.(ready);
    } catch {
        // Readiness signaling is optional and must not block tool registration.
    }

    return {
        ready,
        dispose: () => controller.abort(),
    };
}
