import assert from 'node:assert/strict';
import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import {
    boundValue,
    classGroups,
    classTokens,
    isConditionalExpression,
    lineOf,
    parseSource,
    splitVariant,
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
                    if (/^space-[xy]-/.test(splitVariant(token).utility)) {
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
                const sides = new Map<string, { variant: string; size: string; mask: number }>();
                for (const group of classGroups(node)) {
                    for (const token of group) {
                        const { variant, utility } = splitVariant(token);
                        const match = /^([wh])-(\d+(?:\.\d+)?)$/.exec(utility);
                        if (!match) {
                            continue;
                        }
                        const key = `${variant} ${match[2]}`;
                        const side = sides.get(key) ?? { variant, size: match[2], mask: 0 };
                        side.mask |= match[1] === 'w' ? 1 : 2;
                        sides.set(key, side);
                    }
                }
                for (const { variant, size, mask } of sides.values()) {
                    if (mask === 3) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                STYLING,
                                `Use \`${variant}size-${size}\` instead of \`${variant}w-${size} ${variant}h-${size}\` on <${tagOf(node)}>.`,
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
                const variant = classGroups(node)
                    .map((group) => {
                        const byVariant = new Map<string, Set<string>>();
                        for (const token of group) {
                            const { variant: prefix, utility } = splitVariant(token);
                            const utilities = byVariant.get(prefix) ?? new Set<string>();
                            utilities.add(utility);
                            byVariant.set(prefix, utilities);
                        }
                        return [...byVariant].find(([, utilities]) =>
                            ['overflow-hidden', 'text-ellipsis', 'whitespace-nowrap'].every((utility) =>
                                utilities.has(utility),
                            ),
                        )?.[0];
                    })
                    .find((prefix) => prefix !== undefined);
                if (variant !== undefined) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            STYLING,
                            `Use \`${variant}truncate\` instead of the three utilities on <${tagOf(node)}>.`,
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

void test('truncate suggestions preserve the utility variant', () => {
    const [violation] = truncateShorthand.check([
        parseSource(
            'red/VariantTruncate.vue',
            '<template><span class="md:overflow-hidden md:text-ellipsis md:whitespace-nowrap">x</span></template>',
        ),
    ]);

    assert.ok(violation);
    assert.match(violation.message, /`md:truncate`/);
});

/** Utilities that carry a color, so a `dark:` prefix overrides a semantic token. */
const COLOR_PROPERTIES = new Set(['bg', 'text', 'border', 'ring', 'fill', 'stroke', 'from', 'via', 'to']);

/** A palette shade or a semantic token, optionally with an opacity. */
const COLOR_VALUE = new RegExp(
    '^(?:' +
        [
            '[a-z]+-(?:50|100|200|300|400|500|600|700|800|900|950)',
            '(?:background|foreground|card|popover|primary|secondary|muted|accent|destructive)',
            'border|input|ring|sidebar|white|black|transparent|current',
        ].join('|') +
        ')(?:-[a-z]+)*(?:/\\d{1,3})?$',
);

/** Arbitrary color such as `[#0a0a0a]` or `[var(--brand)]`, never a size like `[13px]`. */
const ARBITRARY_COLOR = /^\[(?:#|rgb|hsl|oklch|color\(|var\(|--)/;

/** The token names the dark-mode color it overrides, e.g. `md:dark:bg-gray-950`. */
function isDarkColorOverride(token: string): boolean {
    const parts = token.split(':');
    const utility = parts.pop() ?? '';
    if (!parts.includes('dark')) {
        return false;
    }
    const dash = utility.indexOf('-');
    if (dash === -1 || !COLOR_PROPERTIES.has(utility.slice(0, dash))) {
        return false;
    }
    const value = utility.slice(dash + 1);
    return COLOR_VALUE.test(value) || ARBITRARY_COLOR.test(value);
}

const darkColorOverrides: Rule = {
    name: 'styling/no-dark-color-overrides',
    convention: STYLING,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                for (const token of classTokens(node)) {
                    if (isDarkColorOverride(token)) {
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
                if (isConditionalExpression(expression) && !/^cn\s*\(/.test(expression)) {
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

const RULES: Array<{ rule: Rule; red: SourceFile[]; green?: SourceFile[] }> = [
    {
        rule: spaceUtilities,
        red: [
            {
                path: 'red/Space.vue',
                source: '<template><CardContent class="space-y-5"><Input /></CardContent></template>',
            },
            {
                path: 'red/VariantSpace.vue',
                source: '<template><CardContent class="md:space-y-5"><Input /></CardContent></template>',
            },
        ],
        green: [
            {
                path: 'green/Stack.vue',
                source: '<template><div class="flex flex-col gap-5"><Input /></div></template>',
            },
        ],
    },
    {
        rule: sizeOverWidthHeight,
        red: [
            {
                path: 'red/Size.vue',
                source: '<template><MyIcon class="h-4 w-4" /></template>',
            },
            {
                path: 'red/VariantSize.vue',
                source: '<template><MyIcon class="md:h-4 md:w-4" /></template>',
            },
        ],
        green: [
            {
                path: 'green/MixedVariantSize.vue',
                source: '<template><MyIcon class="md:w-4 h-4" /></template>',
            },
            {
                path: 'green/Shorthand.vue',
                source: '<template><MyIcon class="size-4" /></template>',
            },
        ],
    },
    {
        rule: truncateShorthand,
        red: [
            {
                path: 'red/Truncate.vue',
                source: '<template><span class="overflow-hidden text-ellipsis whitespace-nowrap">x</span></template>',
            },
            {
                path: 'red/VariantTruncate.vue',
                source: '<template><span class="md:overflow-hidden md:text-ellipsis md:whitespace-nowrap">x</span></template>',
            },
            {
                path: 'red/CnTruncate.vue',
                source: "<template><span :class=\"label ? 'overflow-hidden text-ellipsis whitespace-nowrap' : ''\">x</span></template>",
            },
        ],
        green: [
            {
                path: 'green/BranchTruncate.vue',
                source: "<template><span :class=\"clip ? 'overflow-hidden' : 'text-ellipsis whitespace-nowrap'\">x</span></template>",
            },
            {
                path: 'green/MixedVariantTruncate.vue',
                source: '<template><span class="overflow-hidden md:text-ellipsis lg:whitespace-nowrap">x</span></template>',
            },
        ],
    },
    {
        rule: darkColorOverrides,
        red: [
            {
                path: 'red/Dark.vue',
                source: '<template><p class="bg-white dark:bg-gray-950">x</p></template>',
            },
            {
                path: 'red/DarkVariant.vue',
                source: '<template><p class="md:dark:text-white">x</p></template>',
            },
        ],
        green: [
            {
                path: 'green/DarkUtility.vue',
                source: '<template><p class="dark:border-0 dark:text-lg dark:text-center dark:bg-fixed">x</p></template>',
            },
        ],
    },
    {
        rule: cnForConditionalClasses,
        red: [
            {
                path: 'red/Conditional.vue',
                source: "<template><div :class=\"active ? 'bg-accent' : 'text-muted'\">x</div></template>",
            },
            {
                path: 'red/ConditionalObject.vue',
                source: '<template><div :class="{ \'bg-accent\': active }">x</div></template>',
            },
        ],
        green: [
            {
                path: 'green/OptionalClasses.vue',
                source: '<template><div :class="props.classes?.root">x</div></template>',
            },
            {
                path: 'green/LiteralClasses.vue',
                source: '<template><div :class="\'text-sm\'">x</div></template>',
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

for (const { rule, red, green } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, green, parse });
    });
}
