/**
 * Shared assertion for the convention rules.
 *
 * A rule counts when it fails on a violation and the repository passes. Each rule states the
 * document it enforces, so its message sends the agent to the convention.
 */

import assert from 'node:assert/strict';
import type { ParsedFile, SourceFile, Violation } from './sfc.ts';

export type { ParsedFile, SourceFile, Violation } from './sfc.ts';

export type Rule = {
    /** Rule name, as it appears in the baseline and the report. */
    name: string;
    /** Document that holds the convention, or the canonical example. */
    convention: string;
    check: (files: ParsedFile[]) => Violation[];
    /** Files that already broke the rule the day it arrived. It only shrinks. */
    baseline: string[];
};

export function message(convention: string, instruction: string): string {
    return `${instruction} Convention: ${convention}`;
}

export function describe(violations: Violation[]): string[] {
    return violations.map((violation) => `${violation.path}:${violation.line} ${violation.message}`);
}

/**
 * Prove the rule and hold its baseline.
 *
 * `red` holds the smallest real violations; the rule must report them. On the repository, every
 * reported file must be baselined and every baselined file must still be reported, so a baseline
 * that stopped being needed fails the suite.
 */
export function assertRule(options: {
    rule: Rule;
    files: ParsedFile[];
    red: SourceFile[];
    green?: SourceFile[];
    parse: (file: SourceFile) => ParsedFile;
}): void {
    const { rule, files, red, green = [], parse } = options;

    const detected = rule.check(red.map(parse));
    assert.ok(detected.length > 0, `${rule.name}: the rule missed its violation fixture`);
    assert.deepEqual(
        [...new Set(detected.map((violation) => violation.path))].sort((a, b) => a.localeCompare(b)),
        red.map((file) => file.path).sort((a, b) => a.localeCompare(b)),
        `${rule.name}: the rule must report every violation fixture`,
    );

    if (green.length > 0) {
        assert.deepEqual(
            describe(rule.check(green.map(parse))),
            [],
            `${rule.name}: the rule reported code that follows the convention`,
        );
    }

    const reported = rule.check(files);
    const baselined = new Set(rule.baseline);
    const unexpected = reported.filter((violation) => !baselined.has(violation.path));
    assert.deepEqual(
        describe(unexpected),
        [],
        `${rule.name}: new violations. Fix them, or explain why they are baseline.`,
    );

    const stillBroken = new Set(reported.map((violation) => violation.path));
    const stale = rule.baseline.filter((path) => !stillBroken.has(path));
    assert.deepEqual(
        stale,
        [],
        `${rule.name}: the baseline lists files that follow the convention. Remove them from the baseline: ${stale.join(', ')}`,
    );
}
