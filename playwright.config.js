import { defineConfig } from '@playwright/test';

const appUrl = process.env.APP_URL ?? 'http://127.0.0.1:8000';
const serverPort = new URL(appUrl).port || '8000';
const isCi = Boolean(process.env.CI);

export default defineConfig({
    testDir: './e2e',
    fullyParallel: false,
    forbidOnly: isCi,
    retries: 0,
    reporter: 'list',
    outputDir: './test-results',
    use: {
        baseURL: appUrl,
        trace: 'retain-on-failure',
        screenshot: 'only-on-failure',
    },
    webServer: [
        {
            command: 'cargo run --quiet',
            url: `${appUrl}/up`,
            reuseExistingServer: !isCi,
            timeout: 180_000,
            env: {
                ...process.env,
                APP_URL: appUrl,
                SERVER_PORT: serverPort,
            },
        },
        {
            command: './node_modules/.bin/http-server e2e/host -a 127.0.0.1 -p 4173 -c-1',
            url: 'http://127.0.0.1:4173/',
            reuseExistingServer: !isCi,
            timeout: 30_000,
        },
        {
            command: './node_modules/.bin/http-server e2e/host -a 127.0.0.1 -p 4174 -c-1',
            url: 'http://127.0.0.1:4174/',
            reuseExistingServer: !isCi,
            timeout: 30_000,
        },
    ],
});
