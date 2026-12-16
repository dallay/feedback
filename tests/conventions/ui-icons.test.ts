import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import {
    classTokens,
    importedNames,
    lineOf,
    parseSource,
    staticAttr,
    tagOf,
    vueFiles,
    walk,
    type Node,
    type ParsedFile,
    type SourceFile,
} from './lib/sfc.ts';

const ICONS = '.agents/skills/shadcn-vue/rules/icons.md';
const UI_DIR = 'resources/js/components/ui/';
const LUCIDE = '@lucide/vue';
const OTHER_LIBRARIES = [
    '@tabler/icons-vue',
    '@heroicons/vue',
    '@iconify/vue',
    '@fortawesome/vue-fontawesome',
    'lucide-vue-next',
    'feather-icons',
    'phosphor-vue',
];

const files = vueFiles();
const appFiles = files.filter((file) => !file.path.startsWith(UI_DIR));
const parse = (file: SourceFile) => parseSource(file.path, file.source);
const SIZING = /^(?:size-\S+|w-\d+(?:\.\d+)?|h-\d+(?:\.\d+)?)$/;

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

function iconsOf(file: ParsedFile): Set<string> {
    return importedNames(file.script, LUCIDE);
}

/** True when a component ancestor sizes its own icons; a plain element does not. */
function ownedByComponent(ancestors: Node[]): boolean {
    return ancestors.some((ancestor) => /^[A-Z]/.test(tagOf(ancestor) ?? ''));
}

const iconLibrary: Rule = {
    name: 'icons/configured-icon-library',
    convention: ICONS,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            for (const library of OTHER_LIBRARIES) {
                if (file.script.includes(`'${library}`) || file.script.includes(`"${library}`)) {
                    violations.push({
                        path: file.path,
                        line: 1,
                        message: message(ICONS, `Import icons from ${LUCIDE}, not from ${library}.`),
                    });
                }
            }
        }
        return violations;
    },
};

const buttonIconDataIcon: Rule = {
    name: 'icons/button-icon-data-icon',
    convention: ICONS,
    baseline: [
        'resources/js/components/LanguageMenu.vue',
        'resources/js/components/ThemeSwitcher.vue',
        'resources/js/pages/Projects/CreateProjectDialog.vue',
        'resources/js/pages/Projects/Index.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            const icons = iconsOf(file);
            eachElement(file, (node, ancestors) => {
                const tag = tagOf(node);
                if (!tag || !icons.has(tag)) {
                    return;
                }
                if (!ancestors.some((ancestor) => tagOf(ancestor) === 'Button')) {
                    return;
                }
                if (!['inline-start', 'inline-end'].includes(staticAttr(node, 'data-icon') ?? '')) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            ICONS,
                            `Give <${tag}> inside <Button> data-icon="inline-start" or data-icon="inline-end".`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const noIconSizingClasses: Rule = {
    name: 'icons/no-sizing-classes',
    convention: ICONS,
    baseline: [
        'resources/js/components/SidebarAccount.vue',
        'resources/js/components/WorkspaceSwitcher.vue',
        'resources/js/pages/Dashboard.vue',
        'resources/js/pages/Projects/Index.vue',
        'resources/js/pages/Workspaces/Index.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            const icons = iconsOf(file);
            eachElement(file, (node, ancestors) => {
                const tag = tagOf(node);
                if (!tag || !icons.has(tag)) {
                    return;
                }
                if (!ownedByComponent(ancestors)) {
                    return;
                }
                const sizing = classTokens(node).filter((token) => SIZING.test(token));
                if (sizing.length > 0) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            ICONS,
                            `Remove \`${sizing.join(' ')}\` from <${tag}>: the component sizes its icons.`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const iconPropAsObject: Rule = {
    name: 'icons/icon-prop-as-object',
    convention: ICONS,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const value = staticAttr(node, 'icon');
                if (value === undefined || value === '') {
                    return;
                }
                violations.push({
                    path: file.path,
                    line: lineOf(node),
                    message: message(
                        ICONS,
                        `Pass the icon component as an object (:icon="CheckIcon") instead of the string "${value}".`,
                    ),
                });
            });
        }
        return violations;
    },
};

const RULES: Array<{ rule: Rule; red: SourceFile[]; green?: SourceFile[] }> = [
    {
        rule: iconLibrary,
        red: [
            {
                path: 'red/Library.vue',
                source: '<script setup lang="ts">\nimport { IconCheck } from "@tabler/icons-vue";\n</script>\n<template><div /></template>',
            },
        ],
    },
    {
        rule: buttonIconDataIcon,
        red: [
            {
                path: 'red/ButtonIcon.vue',
                source: '<script setup lang="ts">\nimport { Search } from "@lucide/vue";\n</script>\n<template><Button><Search /> Search</Button></template>',
            },
        ],
    },
    {
        rule: noIconSizingClasses,
        red: [
            {
                path: 'red/IconSize.vue',
                source: '<script setup lang="ts">\nimport { Search } from "@lucide/vue";\n</script>\n<template><DropdownMenuItem><Search class="size-4" /></DropdownMenuItem></template>',
            },
            {
                path: 'red/CommentedImport.vue',
                source: '<script setup lang="ts">\nimport { Search, /* action icon */ Plus } from "@lucide/vue";\n</script>\n<template><Button><Plus class="size-4" /></Button></template>',
            },
        ],
        green: [
            {
                path: 'green/StandaloneIcon.vue',
                source: '<script setup lang="ts">\nimport { Search } from "@lucide/vue";\n</script>\n<template><div><Search class="size-4" /></div></template>',
            },
            {
                path: 'green/ComponentIcon.vue',
                source: '<script setup lang="ts">\nimport { Search } from "@lucide/vue";\n</script>\n<template><DropdownMenuItem><Search /></DropdownMenuItem></template>',
            },
        ],
    },
    {
        rule: iconPropAsObject,
        red: [{ path: 'red/IconProp.vue', source: '<template><StatusBadge icon="check" /></template>' }],
    },
];

for (const { rule, red, green } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, green, parse });
    });
}
