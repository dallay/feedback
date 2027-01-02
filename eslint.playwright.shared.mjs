const STEP_COMMENT_PATTERN = /^\s*(?:step\s+\d+|step\b|\d+\.\s+|arrange\b|act\b|assert\b)/i;

function isTestCall(node) {
    return node.type === 'CallExpression' && node.callee.type === 'Identifier' && node.callee.name === 'test';
}

function isTestMemberCall(node, propertyName) {
    return (
        node.type === 'CallExpression' &&
        node.callee.type === 'MemberExpression' &&
        !node.callee.computed &&
        node.callee.object.type === 'Identifier' &&
        node.callee.object.name === 'test' &&
        node.callee.property.type === 'Identifier' &&
        node.callee.property.name === propertyName
    );
}

function childMatchesTestStep(value) {
    if (Array.isArray(value)) {
        return value.some(containsTestStep);
    }
    return Boolean(value && typeof value.type === 'string' && containsTestStep(value));
}

function containsTestStep(node) {
    if (!node || typeof node !== 'object') {
        return false;
    }
    if (isTestMemberCall(node, 'step')) {
        return true;
    }
    return Object.entries(node).some(([key, value]) => key !== 'parent' && childMatchesTestStep(value));
}

function hasNonEmptyReasonArg(reason) {
    if (reason.type === 'Literal') {
        return typeof reason.value === 'string' && reason.value.trim().length > 0;
    }
    if (reason.type === 'TemplateLiteral') {
        return reason.quasis.some((quasi) => quasi.value.raw.trim().length > 0);
    }
    return false;
}

function isRawSetTimeoutCall(node) {
    if (node.callee.type === 'Identifier' && node.callee.name === 'setTimeout') {
        return true;
    }
    return (
        node.callee.type === 'MemberExpression' &&
        !node.callee.computed &&
        node.callee.property.type === 'Identifier' &&
        node.callee.property.name === 'setTimeout' &&
        !(node.callee.object.type === 'Identifier' && node.callee.object.name === 'test')
    );
}

export const dallayPlaywrightPlugin = {
    rules: {
        'no-raw-set-timeout': {
            meta: {
                type: 'problem',
                docs: {
                    description: 'Disallow raw setTimeout() delays in Playwright specs and helpers.',
                },
                schema: [],
            },
            create(context) {
                return {
                    CallExpression(node) {
                        if (isRawSetTimeoutCall(node)) {
                            context.report({
                                node,
                                message:
                                    'Avoid raw setTimeout() delays in Playwright tests; use web-first assertions or explicit condition waits.',
                            });
                        }
                    },
                };
            },
        },
        'require-conditional-skip': {
            meta: {
                type: 'problem',
                docs: {
                    description:
                        'Require test.skip(condition, reason) to provide a boolean condition and a non-empty reason string.',
                },
                schema: [],
            },
            create(context) {
                return {
                    CallExpression(node) {
                        if (!isTestMemberCall(node, 'skip')) {
                            return;
                        }
                        if (node.arguments.length < 2) {
                            context.report({
                                node,
                                message:
                                    'test.skip() must receive a boolean guard and a clear reason string: test.skip(condition, reason).',
                            });
                            return;
                        }
                        const [condition, reason] = node.arguments;
                        if (condition.type === 'Literal' && condition.value === true) {
                            context.report({
                                node: condition,
                                message: 'test.skip() must use a real runtime boolean guard instead of literal true.',
                            });
                        }
                        if (!hasNonEmptyReasonArg(reason)) {
                            context.report({
                                node: reason,
                                message: 'test.skip(condition, reason) must include a non-empty reason string.',
                            });
                        }
                    },
                };
            },
        },
        'single-test-per-file': {
            meta: {
                type: 'suggestion',
                docs: {
                    description: 'Enforce isolated single-test Playwright spec files to prevent multi-test bloat.',
                },
                schema: [],
            },
            create(context) {
                let testCount = 0;
                return {
                    CallExpression(node) {
                        if (!isTestCall(node)) {
                            return;
                        }
                        testCount += 1;
                        if (testCount > 1) {
                            context.report({
                                node,
                                message:
                                    'Each Playwright spec file should isolate one focused journey (1 test() per spec file).',
                            });
                        }
                    },
                };
            },
        },
        'require-test-steps': {
            meta: {
                type: 'suggestion',
                docs: {
                    description: 'Require explicit test.step() blocks or step comments inside Playwright tests.',
                },
                schema: [],
            },
            create(context) {
                const sourceCode = context.sourceCode;
                return {
                    CallExpression(node) {
                        if (!isTestCall(node) || node.arguments.length < 2) {
                            return;
                        }
                        const testFn = node.arguments[node.arguments.length - 1];
                        if (
                            (testFn.type !== 'ArrowFunctionExpression' && testFn.type !== 'FunctionExpression') ||
                            testFn.body.type !== 'BlockStatement'
                        ) {
                            return;
                        }
                        if (containsTestStep(testFn.body)) {
                            return;
                        }
                        const comments = sourceCode.getCommentsInside(testFn.body);
                        const hasStepComment = comments.some((comment) => STEP_COMMENT_PATTERN.test(comment.value));
                        if (!hasStepComment) {
                            context.report({
                                node,
                                message:
                                    'Structure Playwright tests with test.step() blocks or explicit step comments (e.g. // Step 1: ...).',
                            });
                        }
                    },
                };
            },
        },
    },
};

export function createPlaywrightEslintConfig({ playwright, ignores, files, specFiles, legacyFiles }) {
    return [
        {
            ignores,
        },
        {
            files,
            languageOptions: {
                ecmaVersion: 'latest',
                sourceType: 'module',
            },
            plugins: {
                playwright,
                'dallay-playwright': dallayPlaywrightPlugin,
            },
            rules: {
                'playwright/missing-playwright-await': 'error',
                'playwright/no-eval': 'error',
                'playwright/no-focused-test': 'error',
                'playwright/no-networkidle': 'error',
                'playwright/no-page-pause': 'error',
                'playwright/no-skipped-test': ['error', { allowConditional: true }],
                'playwright/no-wait-for-selector': 'error',
                'playwright/no-wait-for-timeout': 'error',
                'dallay-playwright/no-raw-set-timeout': 'error',
                'dallay-playwright/require-conditional-skip': 'error',
            },
        },
        {
            files: specFiles,
            rules: {
                'dallay-playwright/single-test-per-file': 'error',
                'dallay-playwright/require-test-steps': 'error',
            },
        },
        // Tracked legacy baselines: pre-existing specs awaiting incremental decomposition.
        {
            files: legacyFiles,
            rules: {
                'dallay-playwright/single-test-per-file': 'off',
                'dallay-playwright/require-test-steps': 'off',
            },
        },
    ];
}
