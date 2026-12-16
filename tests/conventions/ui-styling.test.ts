import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import {
    boundValue,
    classTokens,
    lineOf,
    parseSource,
    tagOf,
    vueFiles,
    walk,
    type Node,
    type ParsedFile,
    type SourceFile,
} from './lib/sfc.ts';

const STYLING = '.agents/skills/shadcn-vue/rules/styling.md';
const COMPOSITION = '.agents/skills/shadcn-vue/rules/composition.md';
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

const spaceUtilities: Rule = {
    name: 'styling/no-space-utilities',
    convention: STYLING,
    baseline: [
        'resources/js/pages/Auth/AcceptInvitation.vue',
        'resources/js/pages/Feedback/Show.vue',
        'resources/js/pages/Widget.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                for (const token of classTokens(node)) {
                    if (/^space-[xy]-/.test(token)) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                STYLING,
                                `\`${token}\` on <${tagOf(node)}>. Use gap-* on a flex or grid container instead.`,
                            ),
                        });
                    }
                }
            });
        }
        return violations;
    },
};

const sizeOverWidthHeight: Rule = {
    name: 'styling/size-over-width-height',
    convention: STYLING,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const sides = new Map<string, number>();
                for (const token of classTokens(node)) {
                    const match = /^([wh])-(\d+(?:\.\d+)?)$/.exec(token);
                    if (match) {
                        sides.set(match[2], (sides.get(match[2]) ?? 0) | (match[1] === 'w' ? 1 : 2));
                    }
                }
                for (const [size, mask] of sides) {
                    if (mask === 3) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                STYLING,
                                `Use \`size-${size}\` instead of \`w-${size} h-${size}\` on <${tagOf(node)}>.`,
                            ),
                        });
                    }
                }
            });
        }
        return violations;
    },
};

const truncateShorthand: Rule = {
    name: 'styling/truncate-shorthand',
    convention: STYLING,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const tokens = classTokens(node);
                if (
                    tokens.includes('overflow-hidden') &&
                    tokens.includes('text-ellipsis') &&
                    tokens.includes('whitespace-nowrap')
                ) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            STYLING,
                            `Use \`truncate\` instead of the three utilities on <${tagOf(node)}>.`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const darkColorOverrides: Rule = {
    name: 'styling/no-dark-color-overrides',
    convention: STYLING,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                for (const token of classTokens(node)) {
                    if (/^dark:(?:bg|text|border|ring|fill|stroke|from|via|to)-/.test(token)) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                STYLING,
                                `\`${token}\` on <${tagOf(node)}>. Use a semantic token instead of a dark: color override.`,
                            ),
                        });
                    }
                }
            });
        }
        return violations;
    },
};

const cnForConditionalClasses: Rule = {
    name: 'styling/cn-for-conditional-classes',
    convention: STYLING,
    baseline: [
        'resources/js/components/AppSidebar.vue',
        'resources/js/components/DashboardOverview.vue',
        'resources/js/components/SidebarAccount.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const bound = boundValue(node, 'class');
                if (!bound) {
                    return;
                }
                const expression = bound.trim();
                const conditional = expression.startsWith('{') || /\?|&&|\|\|/.test(expression);
                if (conditional && !/^cn\s*\(/.test(expression)) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            STYLING,
                            `Wrap the :class of <${tagOf(node)}> in cn(...) instead of a manual ternary or object.`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const OVERLAY =
    /^(?:AlertDialog|Dialog|Sheet|Drawer|DropdownMenu|Select|Popover|Tooltip|HoverCard)[A-Za-z]*(?:Content|Overlay)$/;

const manualZIndex: Rule = {
    name: 'styling/no-manual-z-index-on-overlays',
    convention: STYLING,
    baseline: ['resources/js/pages/Projects/CreateProjectDialog.vue'],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const tag = tagOf(node);
                if (!tag || !OVERLAY.test(tag)) {
                    return;
                }
                for (const token of classTokens(node)) {
                    if (token.split(':').pop()?.startsWith('z-')) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                STYLING,
                                `<${tag}> handles its own stacking. Remove \`${token}\` from the overlay component.`,
                            ),
                        });
                    }
                }
            });
        }
        return violations;
    },
};

const separatorOverBorderDivs: Rule = {
    name: 'composition/separator-over-border-divs',
    convention: COMPOSITION,
    baseline: ['resources/js/components/SidebarAccount.vue', 'resources/js/pages/Dashboard.vue'],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                const tag = tagOf(node);
                if (tag === 'hr' || (tag === 'div' && classTokens(node).includes('border-t'))) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            COMPOSITION,
                            `Use <Separator> instead of \`<${tag}${tag === 'div' ? ' class="border-t"' : ''}>\`.`,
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
        rule: spaceUtilities,
        red: [
            {
                path: 'red/Space.vue',
                source: '<template><CardContent class="space-y-5"><Input /></CardContent></template>',
            },
        ],
    },
    {
        rule: sizeOverWidthHeight,
        red: [{ path: 'red/Size.vue', source: '<template><MyIcon class="h-4 w-4" /></template>' }],
    },
    {
        rule: truncateShorthand,
        red: [
            {
                path: 'red/Truncate.vue',
                source: '<template><span class="overflow-hidden text-ellipsis whitespace-nowrap">x</span></template>',
            },
        ],
    },
    {
        rule: darkColorOverrides,
        red: [{ path: 'red/Dark.vue', source: '<template><p class="bg-white dark:bg-gray-950">x</p></template>' }],
    },
    {
        rule: cnForConditionalClasses,
        red: [
            {
                path: 'red/Conditional.vue',
                source: "<template><div :class=\"active ? 'bg-accent' : 'text-muted'\">x</div></template>",
            },
        ],
    },
    {
        rule: manualZIndex,
        red: [
            {
                path: 'red/Overlay.vue',
                source: '<template><DialogContent class="fixed z-50">x</DialogContent></template>',
            },
        ],
    },
    {
        rule: separatorOverBorderDivs,
        red: [{ path: 'red/Separator.vue', source: '<template><div class="border-t">x</div></template>' }],
    },
];

for (const { rule, red } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, parse });
    });
}
