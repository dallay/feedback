import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import { parseSource, vueFiles, type SourceFile } from './lib/sfc.ts';

const AGENTS = '.agents/AGENTS.md';
const UI_DIR = 'resources/js/components/ui/';

const files = vueFiles();
const appFiles = files.filter((file) => !file.path.startsWith(UI_DIR));
const parse = (file: SourceFile) => parseSource(file.path, file.source);

const SCRIPT_TAG = /<script\b[^>]*>/gi;

const scriptSetupFirst: Rule = {
    name: 'vue/script-setup-first',
    convention: AGENTS,
    baseline: [
        'resources/js/components/AppSidebar.vue',
        'resources/js/components/BrandMark.vue',
        'resources/js/components/FeedbackList.vue',
        'resources/js/components/LanguageMenu.vue',
        'resources/js/components/LanguageSwitcher.vue',
        'resources/js/layouts/AppLayout.vue',
        'resources/js/pages/Feedback/Show.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            for (const match of file.source.matchAll(SCRIPT_TAG)) {
                const tag = match[0];
                const setup = tag.search(/\bsetup\b/);
                const lang = tag.search(/\blang\s*=/);
                if (setup === -1 || lang === -1 || setup < lang) {
                    continue;
                }
                const line = file.source.slice(0, match.index).split('\n').length;
                violations.push({
                    path: file.path,
                    line,
                    message: message(
                        AGENTS,
                        `Write \`<script setup lang="ts">\` instead of \`${tag.trim()}\`; \`setup\` comes first.`,
                    ),
                });
            }
        }
        return violations;
    },
};

const RULES: Array<{ rule: Rule; red: SourceFile[] }> = [
    {
        rule: scriptSetupFirst,
        red: [
            {
                path: 'red/Order.vue',
                source: '<script lang="ts" setup>\nconst value = 1;\n</script>\n<template><div>{{ value }}</div></template>',
            },
        ],
    },
];

for (const { rule, red } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, parse });
    });
}
