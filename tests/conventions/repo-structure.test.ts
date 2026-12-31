import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { message } from './lib/rules.ts';
import { withTree } from './lib/tree.ts';

const ROOT = process.cwd();
const AGENTS = '.agents/AGENTS.md';
const AGENTSYNC = '.agents/agentsync.toml';
const LANDING = 'landing/README.md';
const CHANGELOG = 'landing/src/content/changelog';

function filesUnder(folder: string, root = ROOT): string[] {
    const base = join(root, folder);
    try {
        statSync(base);
    } catch (error) {
        if ((error as NodeJS.ErrnoException).code === 'ENOENT') {
            return [];
        }
        throw error;
    }

    return readdirSync(base, { recursive: true, encoding: 'utf8' })
        .filter((name) => statSync(join(base, name)).isFile())
        .map((name) => join(folder, name).replaceAll('\\', '/'));
}

type Target = { source: string; destination: string; type: string };

/** The `[agents.<agent>.targets.<name>]` blocks of the tracked agentsync config. */
function agentsyncTargets(root = ROOT): Target[] {
    const targets: Target[] = [];
    let current: Record<string, string> | undefined;
    for (const raw of readFileSync(join(root, AGENTSYNC), 'utf8').split(/\r?\n/)) {
        const line = raw.trim();
        const section = /^\[agents\.[^.\]]+\.targets\.[^\]]+\]$/.exec(line);
        if (section) {
            current = {};
            targets.push(current as Target);
            continue;
        }
        if (line.startsWith('[')) {
            current = undefined;
            continue;
        }
        const pair = /^(source|destination|type)\s*=\s*(?:"([^"]*)"|'([^']*)')/.exec(line);
        if (pair && current) {
            current[pair[1]] = pair[2] ?? pair[3] ?? '';
        }
    }
    return targets.filter((target) => target.source && target.destination && target.type);
}

const INSTRUCTIONS = ['AGENTS.md', 'CLAUDE.md', 'GEMINI.md', '.github/copilot-instructions.md'];
const SKILL_DIRS = ['.claude/skills', '.codex/skills', '.gemini/skills', '.opencode/skills'];

/** The canonical source every destination must reflect: instructions from a file, skills from a directory. */
const EXPECTED_SOURCE = new Map<string, string>([
    ...INSTRUCTIONS.map((destination) => [destination, 'AGENTS.md'] as [string, string]),
    ...SKILL_DIRS.map((destination) => [destination, 'skills'] as [string, string]),
]);

/** Instructions and skills reach the agents as symlinks, never as copies the next edit desynchronizes. */
function agentsyncViolations(root = ROOT): string[] {
    const violations: string[] = [];
    const targets = agentsyncTargets(root);

    for (const target of targets) {
        if (target.destination.startsWith('.agents/')) {
            violations.push(message(AGENTS, `${AGENTSYNC} targets ${target.destination} inside the source directory.`));
        }
        if (target.source === 'AGENTS.md' && INSTRUCTIONS.includes(target.destination) && target.type !== 'symlink') {
            violations.push(
                message(
                    AGENTS,
                    `${target.destination} uses type "${target.type}". Instructions reach an agent as a symlink.`,
                ),
            );
        }
        if (target.source === 'skills' && target.type !== 'symlink') {
            violations.push(
                message(AGENTS, `${target.destination} uses type "${target.type}". A skills directory is a symlink.`),
            );
        }
    }

    for (const [destination, source] of EXPECTED_SOURCE) {
        const target = targets.find(
            (candidate) => candidate.destination === destination && candidate.type === 'symlink',
        );
        if (!target) {
            violations.push(message(AGENTS, `${AGENTSYNC} has no symlink target for ${destination}.`));
            continue;
        }
        if (target.source !== source) {
            violations.push(message(AGENTS, `${destination} links ${target.source}. It must link ${source}.`));
        }
    }
    return violations;
}

function migrationViolations(root = ROOT): string[] {
    const violations: string[] = [];
    for (const path of filesUnder('database', root)) {
        if (path.startsWith('database/migrations/') && !path.endsWith('.rs')) {
            violations.push(message(AGENTS, `${path} is not a Rust migration.`));
        }
        if (path.endsWith('.sql')) {
            violations.push(
                message(AGENTS, `${path} holds SQL. Migrations are Rust files under database/migrations/.`),
            );
        }
    }
    return violations;
}

function scriptViolations(root = ROOT): string[] {
    const violations: string[] = [];
    const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')) as {
        scripts?: Record<string, string>;
    };
    for (const [name, command] of Object.entries(manifest.scripts ?? {})) {
        const withoutPackages = command
            .replaceAll('vite-plus', '')
            .replaceAll('vite.config', '')
            .replaceAll('@tailwindcss/vite', '')
            .replaceAll('vitest', '');
        if (/(?:^|[\s"';&|(])vite(?=$|[\s"';&|)])/.test(withoutPackages)) {
            violations.push(message(AGENTS, `Script "${name}" calls vite. Use the vp command instead.`));
        }
    }
    return violations;
}

const REQUIRED_TEST_PATTERNS = ['resources/js/**/*.test.ts', 'tests/conventions/**/*.test.ts'] as const;

function tokenizeShellCommand(command: string): string[] {
    const tokens: string[] = [];
    const pattern = /"([^"]*)"|'([^']*)'|(\S+)/g;
    for (const match of command.matchAll(pattern)) {
        tokens.push(match[1] ?? match[2] ?? match[3] ?? '');
    }
    return tokens;
}

function nodeTestTargets(command: string): { targets: string[]; misplacedFlags: string[] } | undefined {
    for (const segment of command.split(/&&|\|\||;/)) {
        const tokens = tokenizeShellCommand(segment.trim());
        const nodeIndex = tokens.indexOf('node');
        if (nodeIndex === -1 || tokens[nodeIndex + 1] !== '--test') {
            continue;
        }
        const targets: string[] = [];
        const misplacedFlags: string[] = [];
        for (const token of tokens.slice(nodeIndex + 2)) {
            if (token.startsWith('-')) {
                if (targets.length > 0) {
                    misplacedFlags.push(token);
                }
                continue;
            }
            targets.push(token);
        }
        return { targets, misplacedFlags };
    }
    return undefined;
}

function testScriptParityViolations(root = ROOT): string[] {
    const violations: string[] = [];
    const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')) as {
        scripts?: Record<string, string>;
    };
    const scripts = manifest.scripts ?? {};
    const parsed = new Map<string, string[]>();

    for (const name of ['test', 'test:coverage'] as const) {
        const command = scripts[name];
        if (!command) {
            violations.push(message(AGENTS, `Script "${name}" is missing from package.json.`));
            continue;
        }
        const result = nodeTestTargets(command);
        if (!result) {
            violations.push(message(AGENTS, `Script "${name}" must invoke node --test with shared test patterns.`));
            continue;
        }
        if (result.misplacedFlags.length > 0) {
            violations.push(
                message(
                    AGENTS,
                    `Script "${name}" places node --test flag(s) after test patterns: ${result.misplacedFlags.join(', ')}.`,
                ),
            );
        }
        for (const required of REQUIRED_TEST_PATTERNS) {
            if (!result.targets.includes(required)) {
                violations.push(message(AGENTS, `Script "${name}" is missing required test pattern "${required}".`));
            }
        }
        parsed.set(name, result.targets);
    }

    const testTargets = parsed.get('test');
    const coverageTargets = parsed.get('test:coverage');
    if (testTargets && coverageTargets) {
        const testKey = testTargets.join(' ');
        const coverageKey = coverageTargets.join(' ');
        if (testKey !== coverageKey) {
            violations.push(
                message(
                    AGENTS,
                    `Scripts "test" (${testKey}) and "test:coverage" (${coverageKey}) must share the same test target patterns.`,
                ),
            );
        }
    }

    return violations;
}

/** Hosts the landing site must never request a font from. */
const REMOTE_FONT_HOSTS = ['fonts.googleapis.com', 'fonts.gstatic.com', 'use.typekit.net', 'fonts.bunny.net'];

function requestsRemoteFont(text: string): boolean {
    return REMOTE_FONT_HOSTS.some((host) => text.includes(host));
}

function remoteFontViolations(root = ROOT): string[] {
    const violations: string[] = [];
    for (const folder of ['landing/src', 'landing/public']) {
        for (const path of filesUnder(folder, root)) {
            if (requestsRemoteFont(readFileSync(join(root, path), 'utf8'))) {
                violations.push(message(LANDING, `${path} requests a remote font. Ship the font file instead.`));
            }
        }
    }
    for (const name of ['landing/astro.config.mjs', 'landing/astro.config.ts', 'landing/astro.config.js']) {
        const config = statSync(join(root, name), { throwIfNoEntry: false });
        if (config && requestsRemoteFont(readFileSync(join(root, name), 'utf8'))) {
            violations.push(message(LANDING, `${name} requests a remote font. Ship the font file instead.`));
        }
    }
    return violations;
}

const FIELDS = ['entryId', 'version', 'date', 'category'] as const;

/** A YAML scalar: quotes removed, and a trailing comment that sits outside the quotes dropped. */
function scalar(raw: string): string {
    const characters = [...raw.trim()];
    let kept = '';
    let quote = '';
    for (const [index, character] of characters.entries()) {
        if (quote) {
            if (character === quote) {
                quote = '';
            }
        } else if (character === '"' || character === "'") {
            quote = character;
        } else if (character === '#' && (index === 0 || /\s/.test(characters[index - 1] ?? ''))) {
            break;
        }
        kept += character;
    }
    return kept.trim().replace(/^["']|["']$/g, '');
}

function changelogEntry(root: string, path: string): Record<string, string> {
    const text = readFileSync(join(root, path), 'utf8');
    const block = /^---\r?\n([\s\S]*?)\r?\n---/.exec(text)?.[1] ?? '';
    const entry: Record<string, string> = {};
    for (const line of block.split(/\r?\n/)) {
        const match = /^([A-Za-z]+):\s*(.*)$/.exec(line);
        if (match) {
            entry[match[1]] = scalar(match[2]);
        }
    }
    return entry;
}

function changelogViolations(root = ROOT): string[] {
    const violations: string[] = [];
    const byLocale: Record<string, Map<string, Record<string, string>>> = { en: new Map(), es: new Map() };
    for (const locale of ['en', 'es']) {
        for (const path of filesUnder(`${CHANGELOG}/${locale}`, root)) {
            const entry = changelogEntry(root, path);
            if (!entry.entryId) {
                violations.push(message(LANDING, `${path} has no entryId.`));
                continue;
            }
            if (byLocale[locale].has(entry.entryId)) {
                violations.push(message(LANDING, `${path} repeats the entryId "${entry.entryId}" in ${locale}.`));
            }
            byLocale[locale].set(entry.entryId, entry);
        }
    }

    for (const locale of ['en', 'es']) {
        const other = locale === 'en' ? 'es' : 'en';
        for (const [entryId, entry] of byLocale[locale]) {
            const counterpart = byLocale[other].get(entryId);
            if (!counterpart) {
                violations.push(
                    message(LANDING, `Changelog entry "${entryId}" exists in ${locale} but not in ${other}.`),
                );
                continue;
            }
            for (const field of FIELDS) {
                if (entry[field] !== counterpart[field]) {
                    violations.push(
                        message(
                            LANDING,
                            `Changelog entry "${entryId}" has ${field} "${entry[field]}" in ${locale} and "${counterpart[field]}" in ${other}.`,
                        ),
                    );
                }
            }
        }
    }
    return violations;
}

test('agent instructions and skills reach the agents as symlinks', () => {
    const config = [
        '[agents.claude.targets.instructions]',
        'source = "AGENTS.md"',
        'destination = "CLAUDE.md"',
        'type = "copy"',
        '',
        '[agents.claude.targets.skills]',
        'source = "skills"',
        'destination = ".claude/skills"',
        'type = "symlink"',
        '',
    ].join('\n');

    withTree({ [AGENTSYNC]: config }, (root) => {
        const violations = agentsyncViolations(root);
        assert.ok(
            violations.some((violation) => violation.includes('CLAUDE.md') && violation.includes('"copy"')),
            violations.join('\n'),
        );
        assert.ok(
            violations.some((violation) => violation.includes('no symlink target for GEMINI.md')),
            violations.join('\n'),
        );
    });

    const literal = config.replaceAll('"', "'");
    withTree({ [AGENTSYNC]: literal }, (root) => {
        const violations = agentsyncViolations(root);
        assert.ok(
            !violations.some((violation) => violation.includes('no symlink target for .claude/skills')),
            `a TOML literal string still declares the skills target:\n${violations.join('\n')}`,
        );
    });

    const wrongSource = [
        '[agents.claude.targets.instructions]',
        'source = "AGENTS.md"',
        'destination = "CLAUDE.md"',
        'type = "symlink"',
        '',
        '[agents.claude.targets.skills]',
        'source = "commands"',
        'destination = ".claude/skills"',
        'type = "symlink"',
        '',
    ].join('\n');
    withTree({ [AGENTSYNC]: wrongSource }, (root) => {
        const violations = agentsyncViolations(root);
        assert.ok(
            violations.some((violation) => violation.includes('.claude/skills links commands')),
            violations.join('\n'),
        );
    });

    assert.deepEqual(agentsyncViolations(), []);
});

test('migrations are Rust files', () => {
    withTree({ 'database/migrations/0001_create_users_table.sql': 'create table users;' }, (root) => {
        assert.deepEqual(migrationViolations(root), [
            message(AGENTS, 'database/migrations/0001_create_users_table.sql is not a Rust migration.'),
            message(
                AGENTS,
                'database/migrations/0001_create_users_table.sql holds SQL. Migrations are Rust files under database/migrations/.',
            ),
        ]);
    });

    assert.deepEqual(migrationViolations(), []);
});

void test('file discovery allows absent fixture directories but propagates inspection errors', () => {
    withTree({}, (root) => {
        assert.deepEqual(filesUnder('missing', root), []);
    });

    withTree(
        { 'database/migrations/0001_create_users_table.sql': 'create table users;' },
        (root) => {
            assert.throws(() => filesUnder('database', root), { code: 'ENOENT' });
        },
        { 'database/migrations/dangling-link.sql': 'missing-target.sql' },
    );
});

test('scripts use vp instead of vite', () => {
    withTree({ 'package.json': JSON.stringify({ scripts: { build: 'vite build', dev: 'vp dev' } }) }, (root) => {
        assert.deepEqual(scriptViolations(root), [
            message(AGENTS, 'Script "build" calls vite. Use the vp command instead.'),
        ]);
    });

    assert.deepEqual(scriptViolations(), []);
});

test('test and test:coverage scripts share the same test target patterns', () => {
    withTree(
        {
            'package.json': JSON.stringify({
                scripts: {
                    test: 'node --test "resources/js/**/*.test.ts" "tests/conventions/**/*.test.ts"',
                    'test:coverage':
                        'node --test --experimental-test-coverage "resources/js/theme.test.ts" "tests/conventions/**/*.test.ts"',
                },
            }),
        },
        (root) => {
            const violations = testScriptParityViolations(root);
            assert.ok(
                violations.some(
                    (violation) =>
                        violation.includes('test:coverage') && violation.includes('resources/js/**/*.test.ts'),
                ),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((violation) => violation.includes('must share the same test target patterns')),
                violations.join('\n'),
            );
        },
    );

    withTree(
        {
            'package.json': JSON.stringify({
                scripts: {
                    test: 'node --test "resources/js/**/*.test.ts" "tests/conventions/**/*.test.ts" "resources/js/extra.test.ts"',
                    'test:coverage':
                        'node --test --experimental-test-coverage "resources/js/**/*.test.ts" "tests/conventions/**/*.test.ts"',
                },
            }),
        },
        (root) => {
            const violations = testScriptParityViolations(root);
            assert.ok(
                violations.some((violation) => violation.includes('must share the same test target patterns')),
                violations.join('\n'),
            );
        },
    );

    withTree(
        {
            'package.json': JSON.stringify({
                scripts: {
                    test: 'node --test "resources/js/**/*.test.ts" "tests/conventions/**/*.test.ts"',
                    'test:coverage':
                        'node --test "resources/js/**/*.test.ts" "tests/conventions/**/*.test.ts" --experimental-test-coverage',
                },
            }),
        },
        (root) => {
            const violations = testScriptParityViolations(root);
            assert.ok(
                violations.some((violation) => violation.includes('places node --test flag(s) after test patterns')),
                violations.join('\n'),
            );
        },
    );

    assert.deepEqual(testScriptParityViolations(), []);
});

test('the landing site ships its own fonts', () => {
    withTree(
        { 'landing/src/styles/landing.css': '@import url("https://fonts.googleapis.com/css2?family=Inter");' },
        (root) => {
            assert.deepEqual(remoteFontViolations(root), [
                message(LANDING, 'landing/src/styles/landing.css requests a remote font. Ship the font file instead.'),
            ]);
        },
    );

    assert.deepEqual(remoteFontViolations(), []);
});

test('changelog entries match across locales', () => {
    withTree(
        {
            [`${CHANGELOG}/en/0-4-0.md`]:
                '---\nlocale: en\nentryId: overview\nversion: 0.4.0\ndate: "2026-12-14"\ncategory: feature\n---\n',
            [`${CHANGELOG}/es/0-4-0.md`]:
                '---\nlocale: es\nentryId: overview\nversion: 0.3.0\ndate: "2026-12-14"\ncategory: fix\n---\n',
            [`${CHANGELOG}/en/0-5-0.md`]:
                '---\nlocale: en\nentryId: only-english\nversion: 0.5.0\ndate: "2026-12-15"\ncategory: fix\n---\n',
        },
        (root) => {
            const violations = changelogViolations(root);
            assert.ok(
                violations.some((violation) => violation.includes('version')),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((violation) => violation.includes('category')),
                violations.join('\n'),
            );
            assert.ok(
                violations.some((violation) => violation.includes('only-english')),
                violations.join('\n'),
            );
        },
    );

    withTree(
        {
            [`${CHANGELOG}/en/0-6-0.md`]:
                '---\nlocale: en\nentryId: comments\nversion: 0.6.0\ndate: "2026-12-16" # release\ncategory: fix\n---\n',
            [`${CHANGELOG}/es/0-6-0.md`]:
                '---\nlocale: es\nentryId: comments\nversion: 0.6.0\ndate: "2026-12-16"\ncategory: fix\n---\n',
        },
        (root) => {
            assert.deepEqual(
                changelogViolations(root),
                [],
                'a trailing YAML comment does not change the value of a field',
            );
        },
    );

    assert.deepEqual(changelogViolations(), []);
});
