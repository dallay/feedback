import http from 'k6/http';
import { check } from 'k6';
import execution from 'k6/execution';
import { Counter } from 'k6/metrics';

const rateLimited = new Counter('widget_rate_limited');
const otherFailure = new Counter('widget_other_failure');

const profiles = { smoke: 20, capacity: 10000 };
const profile = __ENV.PERF_PROFILE ?? 'smoke';
const users = profiles[profile];
if (!Number.isInteger(users)) throw new Error('Choose smoke or capacity.');
const project = __ENV.PERF_PROJECT_ID ?? '';
if (!/^[1-9][0-9]*$/.test(project)) throw new Error('A synthetic project ID is required.');

export const options = {
    scenarios: {
        submit_feedback: {
            executor: 'per-vu-iterations',
            vus: users,
            iterations: 1,
            maxDuration: profile === 'smoke' ? '30s' : '5m',
        },
    },
    maxRedirects: 0,
    thresholds: {
        checks: ['rate==1'],
        http_req_failed: ['rate==0'],
        iterations: [`count==${users}`],
        ...(profile === 'smoke' ? { http_req_duration: ['p(95)<2000'] } : {}),
    },
};

export default function () {
    const response = http.post(
        `http://127.0.0.1:8000/api/feedback/${project}`,
        JSON.stringify({ message: `[perf-fixture] ${execution.vu.idInTest}`, category: 'feature' }),
        {
            headers: { 'Content-Type': 'application/json', Origin: 'http://127.0.0.1:4173' },
            timeout: profile === 'smoke' ? '10s' : '90s',
            responseType: 'text',
        },
    );
    rateLimited.add(Number(response.status === 429));
    otherFailure.add(Number(response.status !== 201 && response.status !== 429));
    check(response, { 'widget accepted feedback (201)': (result) => result.status === 201 });
}

export function handleSummary(data) {
    return {
        '/results/k6-summary.json': JSON.stringify(data, null, 2),
        stdout: `Profile: ${profile}; scheduled users: ${users}\n` +
            `p95: ${data.metrics.http_req_duration?.values['p(95)']} ms; ` +
            `accepted: ${data.metrics.checks?.values.passes ?? 0}; HTTP 429: ${data.metrics.widget_rate_limited?.values.count ?? 0}; other failed writes: ${data.metrics.widget_other_failure?.values.count ?? 0}\n`,
    };
}
