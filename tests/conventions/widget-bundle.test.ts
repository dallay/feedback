import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { gzipSync } from 'node:zlib';
import { withTree } from './lib/tree.ts';

const WIDGET_ENTRY = 'resources/js/widget.ts';
const MAX_WIDGET_FILES = 2;
const MAX_WIDGET_GZIP_BYTES = 55 * 1024;
const FORBIDDEN_PACKAGES = [
    'reka-ui',
    '@floating-ui/dom',
    '@vueuse/core',
    '@lucide/vue',
    'cn',
    'class-variance-authority',
] as const;
const FORBIDDEN_BUNDLE_MARKERS = ['reka-ui', '@floating-ui/dom', '@vueuse/core', '@lucide/vue', 'createLucideIcon'];

interface ManifestEntry {
    file?: string;
    css?: string[];
    imports?: string[];
    dynamicImports?: string[];
}

type BuildManifest = Record<string, ManifestEntry | undefined>;

function extractImportSpecifiers(source: string): string[] {
    const specifiers: string[] = [];
    const importPattern = /\b(?:import|export)\b[^'"]*?\bfrom\s*['"]([^'"]+)['"]/g;
    for (const match of source.matchAll(importPattern)) {
        if (match[1]) {
            specifiers.push(match[1]);
        }
    }
    return specifiers;
}

function widgetSourceViolations(root: string): string[] {
    const violations: string[] = [];
    const filesToCheck = ['resources/js/widget.ts', 'resources/js/pages/Widget.vue'];

    for (const relativePath of filesToCheck) {
        const fullPath = join(root, relativePath);
        if (!existsSync(fullPath)) {
            violations.push(`Missing widget source file: ${relativePath}`);
            continue;
        }
        const source = readFileSync(fullPath, 'utf8');
        for (const specifier of extractImportSpecifiers(source)) {
            if (
                FORBIDDEN_PACKAGES.some((pkg) => specifier === pkg || specifier.startsWith(`${pkg}/`)) ||
                specifier.startsWith('@/components/ui/') ||
                specifier.includes('/components/ui/')
            ) {
                violations.push(`${relativePath} imports forbidden widget dependency "${specifier}".`);
            }
        }
    }

    return violations;
}

function collectWidgetGraphFiles(manifest: BuildManifest): { files: string[]; transitiveImports: string[] } {
    const visited = new Set<string>();
    const files = new Set<string>();
    const transitiveImports: string[] = [];

    function visit(key: string, isRoot: boolean): void {
        if (visited.has(key)) {
            return;
        }
        visited.add(key);

        const entry = manifest[key];
        if (!entry) {
            return;
        }
        if (entry.file) {
            files.add(entry.file);
        }
        for (const cssFile of entry.css ?? []) {
            files.add(cssFile);
        }
        for (const importedKey of [...(entry.imports ?? []), ...(entry.dynamicImports ?? [])]) {
            if (isRoot) {
                transitiveImports.push(importedKey);
            }
            visit(importedKey, false);
        }
    }

    visit(WIDGET_ENTRY, true);
    return { files: [...files], transitiveImports };
}

function widgetManifestViolations(buildDir: string): string[] {
    const violations: string[] = [];
    const manifestPath = join(buildDir, 'manifest.json');
    if (!existsSync(manifestPath)) {
        return [`Missing build manifest at ${manifestPath}.`];
    }

    const manifest = JSON.parse(readFileSync(manifestPath, 'utf8')) as BuildManifest;
    const widgetEntry = manifest[WIDGET_ENTRY];
    if (!widgetEntry?.file) {
        return [`Build manifest is missing the "${WIDGET_ENTRY}" entry.`];
    }

    const { files, transitiveImports } = collectWidgetGraphFiles(manifest);
    if (transitiveImports.length > 0) {
        violations.push(`${WIDGET_ENTRY} must not have transitive JS imports, found: ${transitiveImports.join(', ')}.`);
    }

    if (files.length > MAX_WIDGET_FILES) {
        violations.push(
            `${WIDGET_ENTRY} resolved to ${files.length} files (${files.join(', ')}), exceeding limit of ${MAX_WIDGET_FILES}.`,
        );
    }

    let totalGzipBytes = 0;
    for (const relativeFile of files) {
        const assetPath = join(buildDir, relativeFile);
        if (!existsSync(assetPath)) {
            violations.push(`Missing built widget asset: ${relativeFile}`);
            continue;
        }
        const content = readFileSync(assetPath);
        totalGzipBytes += gzipSync(content).length;

        const text = content.toString('utf8');
        for (const marker of FORBIDDEN_BUNDLE_MARKERS) {
            if (relativeFile.includes(marker) || text.includes(marker)) {
                violations.push(`Built widget asset ${relativeFile} contains forbidden dependency marker "${marker}".`);
            }
        }
    }

    if (totalGzipBytes > MAX_WIDGET_GZIP_BYTES) {
        violations.push(
            `Widget bundle gzipped size is ${totalGzipBytes} bytes (${(totalGzipBytes / 1024).toFixed(2)} KiB), exceeding budget of ${MAX_WIDGET_GZIP_BYTES} bytes.`,
        );
    }

    const loaderPath = join(buildDir, 'feedback-loader.min.js');
    if (!existsSync(loaderPath) || readFileSync(loaderPath, 'utf8').trim().length === 0) {
        violations.push('Missing or empty public/build/feedback-loader.min.js.');
    }

    return violations;
}

function ensureBuildManifest(): void {
    const manifestPath = join(process.cwd(), 'public/build/manifest.json');
    if (existsSync(manifestPath)) {
        return;
    }

    const result = spawnSync('pnpm', ['run', 'build'], {
        cwd: process.cwd(),
        encoding: 'utf8',
    });
    assert.equal(result.status, 0, `pnpm run build failed:\n${result.stdout}\n${result.stderr}`);
}

void test('widget source guard rejects forbidden UI wrapper imports', () => {
    withTree(
        {
            'resources/js/widget.ts': "import Widget from './pages/Widget.vue';\n",
            'resources/js/pages/Widget.vue':
                "<script setup lang=\"ts\">\nimport { SelectRoot } from 'reka-ui';\nimport { Button } from '@/components/ui/button';\n</script>\n<template><div /></template>\n",
        },
        (root) => {
            const violations = widgetSourceViolations(root);
            assert.ok(
                violations.some((item) => item.includes('reka-ui')),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((item) => item.includes('@/components/ui/button')),
                violations.join('\n'),
            );
        },
    );

    assert.deepEqual(widgetSourceViolations(process.cwd()), []);
});

void test('widget bundle manifest guard rejects multi-chunk splits, forbidden libraries, and budget regressions', () => {
    withTree(
        {
            'public/build/manifest.json': JSON.stringify({
                [WIDGET_ENTRY]: {
                    file: 'assets/widget-a.js',
                    css: ['assets/widget-a.css'],
                    imports: ['_shared-chunk.js'],
                },
                '_shared-chunk.js': {
                    file: 'assets/shared-b.js',
                },
            }),
            'public/build/assets/widget-a.js': 'console.log("reka-ui");',
            'public/build/assets/widget-a.css': 'body{color:#000}',
            'public/build/assets/shared-b.js': 'export const x = 1;',
            'public/build/feedback-loader.min.js': '(()=>{})();',
        },
        (root) => {
            const violations = widgetManifestViolations(join(root, 'public/build'));
            assert.ok(
                violations.some((item) => item.includes('transitive JS imports')),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((item) => item.includes('exceeding limit of 2')),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((item) => item.includes('reka-ui')),
                violations.join('\n'),
            );
        },
    );

    withTree(
        {
            'public/build/manifest.json': JSON.stringify({
                [WIDGET_ENTRY]: {
                    file: 'assets/widget-large.js',
                    css: ['assets/widget-large.css'],
                },
            }),
            // Incompressible payload exceeding the 55 KiB gzipped budget.
            'public/build/assets/widget-large.js': randomBytes(64 * 1024).toString('base64'),
            'public/build/assets/widget-large.css': 'body{color:#000}',
            'public/build/feedback-loader.min.js': '(()=>{})();',
        },
        (root) => {
            const violations = widgetManifestViolations(join(root, 'public/build'));
            assert.ok(
                violations.some((item) => item.includes('exceeding budget')),
                violations.join('\n'),
            );
        },
    );

    ensureBuildManifest();
    assert.deepEqual(widgetManifestViolations(join(process.cwd(), 'public/build')), []);
});
