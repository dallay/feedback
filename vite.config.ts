import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins, minifySync, type Plugin } from 'vite-plus';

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
            input: ['resources/js/app.ts', 'resources/js/widget.ts'],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        vue(),
        tailwindcss(),
        minifyFeedbackLoader(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
