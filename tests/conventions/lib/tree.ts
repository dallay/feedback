import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

/** Run a check against a throwaway tree, so its red case lives in the test and not in the repo. */
export function withTree(
    files: Record<string, string>,
    run: (root: string) => void,
    links: Record<string, string> = {},
): void {
    const root = mkdtempSync(join(tmpdir(), 'conventions-'));
    try {
        for (const [path, content] of Object.entries(files)) {
            const full = join(root, path);
            mkdirSync(dirname(full), { recursive: true });
            writeFileSync(full, content);
        }
        for (const [path, target] of Object.entries(links)) {
            const full = join(root, path);
            mkdirSync(dirname(full), { recursive: true });
            symlinkSync(target, full);
        }
        run(root);
    } finally {
        rmSync(root, { recursive: true, force: true });
    }
}
