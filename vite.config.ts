import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import laravel from 'laravel-vite-plugin';
import { build, defineConfig, lazyPlugins, minifySync, type Plugin } from 'vite-plus';

const WIDGET_ENTRY = 'resources/js/widget.ts';
const WIDGET_MANIFEST_FILE = '.widget-manifest.json';

function minifyFeedbackLoader(): Plugin {
    return {
        name: 'minify-feedback-loader',
        apply: 'build',
        generateBundle() {
            const loaderPath = resolve(process.cwd(), 'public/feedback-loader.js');
            const source = readFileSync(loaderPath, 'utf8');
            const result = minifySync('feedback-loader.js', source);

            if (result.errors.length > 0) {
                throw new Error(`Failed to minify public/feedback-loader.js: ${result.errors.join(', ')}`);
            }

            this.emitFile({
                type: 'asset',
                fileName: 'feedback-loader.min.js',
                source: result.code,
            });
        },
    };
}

function buildStandaloneWidget(): Plugin {
    let isSsrBuild = false;
    let outDir = resolve(process.cwd(), 'public/build');

    return {
        name: 'build-standalone-widget',
        apply: 'build',
        configResolved(config) {
            isSsrBuild = Boolean(config.build.ssr);
            outDir = resolve(config.root, config.build.outDir);
        },
        async closeBundle() {
            if (isSsrBuild) {
                return;
            }

            const rootDir = process.cwd();
            await build({
                configFile: false,
                root: rootDir,
                base: '/build/',
                publicDir: false,
                resolve: {
                    alias: {
                        '@': resolve(rootDir, 'resources/js'),
                    },
                },
                plugins: [vue(), tailwindcss()],
                build: {
                    outDir,
                    emptyOutDir: false,
                    manifest: WIDGET_MANIFEST_FILE,
                    rolldownOptions: {
                        input: WIDGET_ENTRY,
                        output: {
                            codeSplitting: false,
                        },
                    },
                },
            });

            const appManifestPath = resolve(outDir, 'manifest.json');
            const widgetManifestPath = resolve(outDir, WIDGET_MANIFEST_FILE);
            const appManifest = JSON.parse(readFileSync(appManifestPath, 'utf8')) as Record<string, unknown>;
            const widgetManifest = JSON.parse(readFileSync(widgetManifestPath, 'utf8')) as Record<string, unknown>;
            const widgetEntry = widgetManifest[WIDGET_ENTRY];

            if (!widgetEntry) {
                throw new Error(`Standalone widget build did not emit a manifest entry for ${WIDGET_ENTRY}.`);
            }

            appManifest[WIDGET_ENTRY] = widgetEntry;
            writeFileSync(appManifestPath, `${JSON.stringify(appManifest, null, 2)}\n`, 'utf8');
            rmSync(widgetManifestPath, { force: true });
        },
    };
}

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**'],
        // Vue-aware type checking runs separately via vue-tsc.
        options: { denyWarnings: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'landing/**'],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: ['resources/js/app.ts'],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        vue(),
        tailwindcss(),
        minifyFeedbackLoader(),
        buildStandaloneWidget(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
