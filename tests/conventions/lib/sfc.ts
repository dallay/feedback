/**
 * Small parser helpers for the convention rules in this directory.
 *
 * The rules run on the Vue compiler the repository already installs (`vue/compiler-sfc`), so a
 * rule sees the same template tree the build sees.
 */

import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'vue/compiler-sfc';

export type SourceFile = { path: string; source: string };

export type ParsedFile = SourceFile & {
    script: string;
    template: Node | null;
};

export type Violation = { path: string; line: number; message: string };

const ELEMENT = 1;
const ROOT = 0;
const ATTRIBUTE = 6;
const DIRECTIVE = 7;

type Prop = {
    type: number;
    name: string;
    arg?: { content: string } | null;
    value?: { content: string } | null;
    exp?: { content: string } | null;
};

export type Node = {
    type: number;
    tag?: string;
    props?: Prop[];
    children?: Node[];
    loc?: { start: { line: number } };
};

/** Parse one SFC from memory, for the red cases of a rule. */
export function parseSource(path: string, source: string): ParsedFile {
    const { descriptor } = parse(source, { filename: path });
    return {
        path,
        source,
        script: `${descriptor.script?.content ?? ''}\n${descriptor.scriptSetup?.content ?? ''}`,
        template: (descriptor.template?.ast as Node | undefined) ?? null,
    };
}

let cached: ParsedFile[] | undefined;

/** Every `.vue` file the app owns, parsed once per process. */
export function vueFiles(root = 'resources/js'): ParsedFile[] {
    if (root === 'resources/js' && cached) {
        return cached;
    }
    const files = readdirSync(root, { recursive: true, encoding: 'utf8' })
        .filter((name) => name.endsWith('.vue'))
        .sort()
        .map((name) => {
            const path = join(root, name).replaceAll('\\', '/');
            return parseSource(path, readFileSync(path, 'utf8'));
        });
    if (root === 'resources/js') {
        cached = files;
    }
    return files;
}

/** Pre-order walk of the template, carrying the element ancestors of each node. */
export function walk(node: Node, visit: (node: Node, ancestors: Node[]) => void, ancestors: Node[] = []): void {
    visit(node, ancestors);
    for (const child of node.children ?? []) {
        if (child.type === ELEMENT || child.type === ROOT) {
            walk(child, visit, [...ancestors, node]);
        }
    }
}

export function tagOf(node: Node): string | undefined {
    return node.type === ELEMENT ? node.tag : undefined;
}

function props(node: Node): Prop[] {
    return node.props ?? [];
}

/** Static attribute value, or `undefined` when the element does not have it. */
export function staticAttr(node: Node, name: string): string | undefined {
    return props(node).find((prop) => prop.type === ATTRIBUTE && prop.name === name)?.value?.content;
}

/** Bound value of `:name`, or `undefined` when the element does not bind it. */
export function boundValue(node: Node, name: string): string | undefined {
    return props(node).find((prop) => prop.type === DIRECTIVE && prop.name === 'bind' && prop.arg?.content === name)
        ?.exp?.content;
}

/** True when the element sets `name`, statically or through `:name`. */
export function hasAttr(node: Node, name: string): boolean {
    return props(node).some(
        (prop) =>
            (prop.type === ATTRIBUTE && prop.name === name) ||
            (prop.type === DIRECTIVE && prop.name === 'bind' && prop.arg?.content === name),
    );
}

const QUOTED = /`([^`]*)`|'([^']*)'|"([^"]*)"/g;

/** Class utility tokens, including the literals a `:class` expression carries. */
export function classTokens(node: Node): string[] {
    const parts: string[] = [];
    const fixed = staticAttr(node, 'class');
    if (fixed) {
        parts.push(fixed);
    }
    const bound = boundValue(node, 'class');
    if (bound) {
        for (const match of bound.matchAll(QUOTED)) {
            parts.push(match[1] ?? match[2] ?? match[3] ?? '');
        }
    }
    return parts.join(' ').split(/\s+/).filter(Boolean);
}

/** Names imported from a module, e.g. the icon names imported from `@lucide/vue`. */
export function importedNames(script: string, module: string): Set<string> {
    const names = new Set<string>();
    for (const statement of script.split(/\bimport\b/).slice(1)) {
        const match = /^\s*\{([^}]*)\}\s*from\s*['"]([^'"]+)['"]/.exec(statement);
        if (!match || match[2] !== module) {
            continue;
        }
        for (const part of match[1].split(',')) {
            const name = part
                .trim()
                .split(/\s+as\s+/)
                .pop()
                ?.trim();
            if (name) {
                names.add(name);
            }
        }
    }
    return names;
}

export function lineOf(node: Node): number {
    return node.loc?.start.line ?? 0;
}
