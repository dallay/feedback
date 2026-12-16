import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { withTree } from './lib/tree.ts';

const CONVENTION = 'Convention: docs/architecture/hexagonal-feedback.md';

/** The repository script is the rule: it guards the entry points and the framework-free core. */
function boundaries(root?: string, strict = false): { status: number | null; output: string } {
    const args = ['scripts/check-feedback-boundaries.py', ...(root ? [root] : []), ...(strict ? ['--strict'] : [])];
    const result = spawnSync('python3', args, { encoding: 'utf8' });
    return { status: result.status, output: `${result.stdout}${result.stderr}`.trim() };
}

test('domain and application modules stay free of framework types', () => {
    withTree(
        {
            'src/beta_waitlist/application.rs': 'use laravel::db;\n',
            'src/beta_waitlist/domain.rs': 'pub fn value() -> u8 { 1 }\n',
            'src/webhooks/application.rs': 'use super::laravel_adapter;\n',
        },
        (root) => {
            const { status, output } = boundaries(root);
            assert.equal(status, 1);
            assert.ok(output.includes('src/beta_waitlist/application.rs'), output);
            assert.ok(output.includes(CONVENTION), output);
        },
    );

    const { status, output } = boundaries();
    assert.equal(status, 0, output);
});

void test('the boundary check discovers new top-level domain and application modules', () => {
    withTree(
        {
            'src/new_capability/domain.rs': 'use laravel::db;\n',
            'src/another_capability/application.rs': 'use crate::models::Project;\n',
        },
        (root) => {
            const { status, output } = boundaries(root);
            assert.equal(status, 1);
            assert.ok(output.includes('src/new_capability/domain.rs'), output);
            assert.ok(output.includes('src/another_capability/application.rs'), output);
        },
    );
});

test('strict boundary checks require every application handler', () => {
    withTree({}, (root) => {
        const partial = boundaries(root);
        assert.equal(partial.status, 0, partial.output);

        const { status, output } = boundaries(root, true);
        assert.equal(status, 1);
        for (const handler of ['widget.rs', 'feedback.rs', 'dashboard.rs', 'projects.rs']) {
            assert.ok(output.includes(handler), output);
        }
    });
});
