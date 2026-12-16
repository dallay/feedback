import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import {
    classTokens,
    hasAttr,
    lineOf,
    parseSource,
    tagOf,
    vueFiles,
    walk,
    type Node,
    type ParsedFile,
    type SourceFile,
} from './lib/sfc.ts';

const COMPOSITION = '.agents/skills/shadcn-vue/rules/composition.md';
const FORMS = '.agents/skills/shadcn-vue/rules/forms.md';
const UI_DIR = 'resources/js/components/ui/';

const files = vueFiles();
const appFiles = files.filter((file) => !file.path.startsWith(UI_DIR));
const parse = (file: SourceFile) => parseSource(file.path, file.source);

function eachElement(file: ParsedFile, visit: (node: Node, ancestors: Node[]) => void): void {
    if (!file.template) {
        return;
    }
    walk(file.template, (node, ancestors) => {
        if (tagOf(node)) {
            visit(node, ancestors);
        }
    });
}

function descendantTags(node: Node): string[] {
    const tags: string[] = [];
    walk(node, (child) => {
        const tag = tagOf(child);
        if (tag) {
            tags.push(tag);
        }
    });
    return tags;
}

const GROUPS: Record<string, string> = {
    SelectItem: 'SelectGroup',
    SelectLabel: 'SelectGroup',
    DropdownMenuItem: 'DropdownMenuGroup',
    DropdownMenuLabel: 'DropdownMenuGroup',
    DropdownMenuSub: 'DropdownMenuGroup',
    MenubarItem: 'MenubarGroup',
    ContextMenuItem: 'ContextMenuGroup',
    CommandItem: 'CommandGroup',
};

const groupItems: Rule = {
    name: 'composition/items-inside-group',
    convention: COMPOSITION,
    baseline: ['resources/js/components/SidebarAccount.vue', 'resources/js/components/WorkspaceSwitcher.vue'],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node, ancestors) => {
                const tag = tagOf(node);
                const group = tag ? GROUPS[tag] : undefined;
                if (!tag || !group) {
                    return;
                }
                const container = [...ancestors]
                    .reverse()
                    .map((ancestor) => tagOf(ancestor))
                    .find((ancestorTag) => ancestorTag && /(?:Group|Content)$/.test(ancestorTag));
                if (container !== group) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(COMPOSITION, `Wrap <${tag}> in <${group}> inside the content container.`),
                    });
                }
            });
        }
        return violations;
    },
};

const overlayTitle: Rule = {
    name: 'composition/overlay-needs-title',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const tag = tagOf(node);
                const family = tag ? /^(AlertDialog|Dialog|Sheet|Drawer)Content$/.exec(tag) : null;
                if (!tag || !family) {
                    return;
                }
                if (!descendantTags(node).includes(`${family[1]}Title`)) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            COMPOSITION,
                            `<${tag}> needs <${family[1]}Title>, visually hidden with class="sr-only" when needed.`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const moduleImport = (script: string, module: string): boolean =>
    new RegExp(`from\\s*['"][^'"]*components/ui/${module}['"]`).test(script);

const legacyFormComponents: Rule = {
    name: 'forms/no-legacy-form-components',
    convention: FORMS,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            if (moduleImport(file.script, 'form')) {
                violations.push({
                    path: file.path,
                    line: 1,
                    message: message(
                        FORMS,
                        'Use FieldGroup and Field instead of the deprecated Form, FormField and FormItem.',
                    ),
                });
            }
        }
        return violations;
    },
};

const legacyToast: Rule = {
    name: 'composition/no-legacy-toast',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            if (moduleImport(file.script, 'toast') || moduleImport(file.script, 'use-toast')) {
                violations.push({
                    path: file.path,
                    line: 1,
                    message: message(
                        COMPOSITION,
                        'The Toast component is deprecated. Use vue-sonner with a mounted Toaster.',
                    ),
                });
            }
        }
        return violations;
    },
};

const tabsTriggerInList: Rule = {
    name: 'composition/tabs-trigger-inside-tabs-list',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node, ancestors) => {
                if (tagOf(node) !== 'TabsTrigger') {
                    return;
                }
                if (!ancestors.some((ancestor) => tagOf(ancestor) === 'TabsList')) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            COMPOSITION,
                            'Render <TabsTrigger> inside <TabsList>, never directly inside <Tabs>.',
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const skeletonForLoading: Rule = {
    name: 'composition/skeleton-for-loading',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                if (tagOf(node) !== 'Skeleton' && classTokens(node).includes('animate-pulse')) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            COMPOSITION,
                            'Use <Skeleton> for loading placeholders instead of a styled div.',
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const PALETTE =
    /\bbg-(?:slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)-\d+/;

const badgeOverStyledSpan: Rule = {
    name: 'composition/badge-over-styled-span',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const tokens = classTokens(node);
                if (tagOf(node) === 'span' && tokens.includes('rounded-full') && PALETTE.test(tokens.join(' '))) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(COMPOSITION, 'Use <Badge variant="secondary"> instead of a styled span.'),
                    });
                }
            });
        }
        return violations;
    },
};

const buttonNoLoadingProp: Rule = {
    name: 'composition/button-without-loading-prop',
    convention: COMPOSITION,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                if (
                    tagOf(node) === 'Button' &&
                    ['isPending', 'isLoading', 'is-pending', 'is-loading'].some((name) => hasAttr(node, name))
                ) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            COMPOSITION,
                            'Compose <Spinner data-icon="inline-start" /> with disabled instead of a loading prop.',
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const RULES: Array<{ rule: Rule; red: SourceFile[] }> = [
    {
        rule: groupItems,
        red: [
            {
                path: 'red/Group.vue',
                source: '<template><SelectContent><SelectItem value="a">a</SelectItem></SelectContent></template>',
            },
        ],
    },
    {
        rule: overlayTitle,
        red: [
            {
                path: 'red/Title.vue',
                source: '<template><DialogContent><DialogDescription>x</DialogDescription></DialogContent></template>',
            },
        ],
    },
    {
        rule: legacyFormComponents,
        red: [
            {
                path: 'red/LegacyForm.vue',
                source: '<script setup lang="ts">\nimport { FormField } from "@/components/ui/form";\n</script>\n<template><div /></template>',
            },
        ],
    },
    {
        rule: legacyToast,
        red: [
            {
                path: 'red/LegacyToast.vue',
                source: '<script setup lang="ts">\nimport { useToast } from "@/components/ui/use-toast";\n</script>\n<template><div /></template>',
            },
        ],
    },
    {
        rule: tabsTriggerInList,
        red: [
            {
                path: 'red/Tabs.vue',
                source: '<template><TabsRoot><TabsTrigger value="a">a</TabsTrigger></TabsRoot></template>',
            },
        ],
    },
    {
        rule: skeletonForLoading,
        red: [{ path: 'red/Skeleton.vue', source: '<template><div class="animate-pulse h-4" /></template>' }],
    },
    {
        rule: badgeOverStyledSpan,
        red: [
            {
                path: 'red/Badge.vue',
                source: '<template><span class="rounded-full bg-green-100 px-2">Active</span></template>',
            },
        ],
    },
    {
        rule: buttonNoLoadingProp,
        red: [
            {
                path: 'red/Loading.vue',
                source: '<template><Button :is-loading="busy">Save</Button></template>',
            },
        ],
    },
];

for (const { rule, red } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, parse });
    });
}
