import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import test from 'node:test';

interface OklchColor {
    l: number;
    c: number;
    h: number;
    alpha: number;
}

interface Rgb {
    r: number;
    g: number;
    b: number;
}

const APP_CSS_PATH = 'resources/css/app.css';
const UI_DIR = 'resources/js/components/ui';
const WCAG_AA_TEXT = 4.5;
const WCAG_AA_NON_TEXT = 3.0;

const SYNCED_DARK_TOKENS = [
    '--background',
    '--card',
    '--muted',
    '--muted-foreground',
    '--destructive',
    '--input',
    '--ring',
    '--sidebar-ring',
] as const;

function clamp01(value: number): number {
    return Math.min(1, Math.max(0, value));
}

function linearToSrgb(channel: number): number {
    const c = clamp01(channel);
    return c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
}

function srgbToLinear(channel: number): number {
    const c = clamp01(channel);
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function parseOklch(raw: string): OklchColor {
    const match = /^oklch\(\s*([\d.]+%?)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.]+%?))?\s*\)$/.exec(raw.trim());
    assert.ok(match, `Expected an oklch(...) token value, got: ${raw}`);

    const lRaw = match[1];
    const l = lRaw.endsWith('%') ? Number.parseFloat(lRaw) / 100 : Number.parseFloat(lRaw);
    const c = Number.parseFloat(match[2]);
    const h = Number.parseFloat(match[3]);
    const alphaRaw = match[4];
    const alpha =
        alphaRaw === undefined
            ? 1
            : alphaRaw.endsWith('%')
              ? Number.parseFloat(alphaRaw) / 100
              : Number.parseFloat(alphaRaw);

    return { l, c, h, alpha: clamp01(alpha) };
}

function oklchToSrgb(color: OklchColor): Rgb {
    const hRad = (color.h * Math.PI) / 180;
    const a = color.c * Math.cos(hRad);
    const b = color.c * Math.sin(hRad);

    const lPrime = color.l + 0.3963377774 * a + 0.2158037573 * b;
    const mPrime = color.l - 0.1055613458 * a - 0.0638541728 * b;
    const sPrime = color.l - 0.0894841775 * a - 1.291485548 * b;

    const l = lPrime ** 3;
    const m = mPrime ** 3;
    const s = sPrime ** 3;

    const rLin = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    const gLin = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    const bLin = -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s;

    return {
        r: linearToSrgb(rLin),
        g: linearToSrgb(gLin),
        b: linearToSrgb(bLin),
    };
}

function compositeOver(foreground: Rgb, alpha: number, background: Rgb): Rgb {
    return {
        r: foreground.r * alpha + background.r * (1 - alpha),
        g: foreground.g * alpha + background.g * (1 - alpha),
        b: foreground.b * alpha + background.b * (1 - alpha),
    };
}

function relativeLuminance(rgb: Rgb): number {
    return 0.2126 * srgbToLinear(rgb.r) + 0.7152 * srgbToLinear(rgb.g) + 0.0722 * srgbToLinear(rgb.b);
}

function contrastRatio(foreground: Rgb, background: Rgb): number {
    const fgLum = relativeLuminance(foreground);
    const bgLum = relativeLuminance(background);
    const lighter = Math.max(fgLum, bgLum);
    const darker = Math.min(fgLum, bgLum);
    return (lighter + 0.05) / (darker + 0.05);
}

function resolveColorOnSurface(color: OklchColor, surface: Rgb): Rgb {
    const fg = oklchToSrgb(color);
    return color.alpha < 1 ? compositeOver(fg, color.alpha, surface) : fg;
}

function extractCssBlock(css: string, selectorPattern: RegExp): string {
    const match = selectorPattern.exec(css);
    assert.ok(match, `Could not find CSS block matching ${selectorPattern}`);
    const openBraceIndex = match.index + match[0].length - 1;
    let depth = 0;

    for (let i = openBraceIndex; i < css.length; i++) {
        if (css[i] === '{') {
            depth++;
        } else if (css[i] === '}') {
            depth--;
            if (depth === 0) {
                return css.slice(openBraceIndex + 1, i);
            }
        }
    }

    assert.fail(`Unclosed CSS block matching ${selectorPattern}`);
}

function parseTokens(block: string): Map<string, string> {
    const tokens = new Map<string, string>();
    const tokenPattern = /(--[a-z0-9-]+)\s*:\s*([^;]+);/g;

    for (const match of block.matchAll(tokenPattern)) {
        tokens.set(match[1], match[2].trim());
    }

    return tokens;
}

function requireToken(tokens: Map<string, string>, name: string, blockLabel: string): OklchColor {
    const raw = tokens.get(name);
    assert.ok(raw, `Missing token ${name} in ${blockLabel}`);
    return parseOklch(raw);
}

function assertContrast(label: string, foreground: Rgb, background: Rgb, minimum: number): void {
    const ratio = contrastRatio(foreground, background);
    assert.ok(
        ratio >= minimum,
        `${label} contrast is ${ratio.toFixed(2)}:1, below WCAG 2.2 AA minimum ${minimum.toFixed(1)}:1`,
    );
}

function checkThemeTokens(css: string): void {
    const lightBlock = extractCssBlock(css, /(?:^|\n):root\s*\{/);
    const explicitDarkBlock = extractCssBlock(css, /:root\[data-theme='dark'\],\s*\.dark\s*\{/);
    const mediaDarkOuter = extractCssBlock(css, /@media\s*\(prefers-color-scheme:\s*dark\)\s*\{/);
    const mediaDarkBlock = extractCssBlock(mediaDarkOuter, /:root[^{]*\{/);

    const light = parseTokens(lightBlock);
    const explicitDark = parseTokens(explicitDarkBlock);
    const mediaDark = parseTokens(mediaDarkBlock);

    for (const token of SYNCED_DARK_TOKENS) {
        assert.equal(
            mediaDark.get(token),
            explicitDark.get(token),
            `Dark-mode token ${token} differs between .dark and @media (prefers-color-scheme: dark)`,
        );
    }

    // Light-mode contrast checks
    const lightBg = oklchToSrgb(requireToken(light, '--background', ':root'));
    const lightCard = oklchToSrgb(requireToken(light, '--card', ':root'));
    const lightMuted = oklchToSrgb(requireToken(light, '--muted', ':root'));
    const lightInput = requireToken(light, '--input', ':root');
    const lightRing = requireToken(light, '--ring', ':root');
    const lightSidebarRing = requireToken(light, '--sidebar-ring', ':root');
    const lightMutedFg = requireToken(light, '--muted-foreground', ':root');
    const lightDestructive = requireToken(light, '--destructive', ':root');

    assertContrast(
        'light --input on --background',
        resolveColorOnSurface(lightInput, lightBg),
        lightBg,
        WCAG_AA_NON_TEXT,
    );
    assertContrast(
        'light --input on --muted',
        resolveColorOnSurface(lightInput, lightMuted),
        lightMuted,
        WCAG_AA_NON_TEXT,
    );
    assertContrast(
        'light --ring on --background',
        resolveColorOnSurface(lightRing, lightBg),
        lightBg,
        WCAG_AA_NON_TEXT,
    );
    assertContrast('light --ring on --card', resolveColorOnSurface(lightRing, lightCard), lightCard, WCAG_AA_NON_TEXT);
    assertContrast(
        'light --ring on --muted',
        resolveColorOnSurface(lightRing, lightMuted),
        lightMuted,
        WCAG_AA_NON_TEXT,
    );
    assertContrast(
        'light --sidebar-ring on --background',
        resolveColorOnSurface(lightSidebarRing, lightBg),
        lightBg,
        WCAG_AA_NON_TEXT,
    );
    assertContrast(
        'light --sidebar-ring on --muted',
        resolveColorOnSurface(lightSidebarRing, lightMuted),
        lightMuted,
        WCAG_AA_NON_TEXT,
    );
    assertContrast(
        'light --muted-foreground on --background',
        resolveColorOnSurface(lightMutedFg, lightBg),
        lightBg,
        WCAG_AA_TEXT,
    );
    assertContrast(
        'light --muted-foreground on --muted',
        resolveColorOnSurface(lightMutedFg, lightMuted),
        lightMuted,
        WCAG_AA_TEXT,
    );

    const lightDestructiveSrgb = oklchToSrgb(lightDestructive);
    const lightDestructiveBg10 = compositeOver(lightDestructiveSrgb, 0.1, lightBg);
    const lightDestructiveBg20 = compositeOver(lightDestructiveSrgb, 0.2, lightBg);

    assertContrast('light --destructive on --background', lightDestructiveSrgb, lightBg, WCAG_AA_TEXT);
    assertContrast(
        'light --destructive on bg-destructive/10',
        lightDestructiveSrgb,
        lightDestructiveBg10,
        WCAG_AA_TEXT,
    );
    assertContrast(
        'light --destructive on hover:bg-destructive/20',
        lightDestructiveSrgb,
        lightDestructiveBg20,
        WCAG_AA_TEXT,
    );

    // Dark-mode contrast checks (explicit .dark and @media prefers-color-scheme: dark are verified identical above)
    for (const [label, tokens] of [
        ['.dark', explicitDark],
        ['@media (prefers-color-scheme: dark)', mediaDark],
    ] as const) {
        const darkBg = oklchToSrgb(requireToken(tokens, '--background', label));
        const darkCard = oklchToSrgb(requireToken(tokens, '--card', label));
        const darkMuted = oklchToSrgb(requireToken(tokens, '--muted', label));
        const darkInput = requireToken(tokens, '--input', label);
        const darkRing = requireToken(tokens, '--ring', label);
        const darkSidebarRing = requireToken(tokens, '--sidebar-ring', label);
        const darkMutedFg = requireToken(tokens, '--muted-foreground', label);

        assert.equal(darkInput.alpha, 1, `${label} --input must be opaque (no alpha blending drift)`);
        assertContrast(`${label} --input on --background`, oklchToSrgb(darkInput), darkBg, WCAG_AA_NON_TEXT);
        assertContrast(`${label} --input on --card`, oklchToSrgb(darkInput), darkCard, WCAG_AA_NON_TEXT);
        assertContrast(
            `${label} --ring on --background`,
            resolveColorOnSurface(darkRing, darkBg),
            darkBg,
            WCAG_AA_NON_TEXT,
        );
        assertContrast(
            `${label} --ring on --card`,
            resolveColorOnSurface(darkRing, darkCard),
            darkCard,
            WCAG_AA_NON_TEXT,
        );
        assertContrast(
            `${label} --ring on --muted`,
            resolveColorOnSurface(darkRing, darkMuted),
            darkMuted,
            WCAG_AA_NON_TEXT,
        );
        assertContrast(
            `${label} --sidebar-ring on --background`,
            resolveColorOnSurface(darkSidebarRing, darkBg),
            darkBg,
            WCAG_AA_NON_TEXT,
        );
        assertContrast(
            `${label} --sidebar-ring on --card`,
            resolveColorOnSurface(darkSidebarRing, darkCard),
            darkCard,
            WCAG_AA_NON_TEXT,
        );
        assertContrast(
            `${label} --muted-foreground on --background`,
            resolveColorOnSurface(darkMutedFg, darkBg),
            darkBg,
            WCAG_AA_TEXT,
        );
        assertContrast(
            `${label} --muted-foreground on --muted`,
            resolveColorOnSurface(darkMutedFg, darkMuted),
            darkMuted,
            WCAG_AA_TEXT,
        );
    }

    const baseLayer = extractCssBlock(css, /@layer\s+base\s*\{/);
    assert.ok(
        !baseLayer.includes('outline-ring/50'),
        '@layer base must use opaque outline-ring instead of translucent outline-ring/50',
    );
}

function collectUiPrimitiveFiles(dir: string): string[] {
    const results: string[] = [];
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const fullPath = join(dir, entry.name);
        if (entry.isDirectory()) {
            results.push(...collectUiPrimitiveFiles(fullPath));
        } else if (entry.name.endsWith('.vue') || entry.name.endsWith('.ts')) {
            results.push(fullPath);
        }
    }
    return results.sort((a, b) => a.localeCompare(b));
}

function findFocusRingViolations(filePath: string, source: string): string[] {
    const violations: string[] = [];
    const lines = source.split('\n');

    for (let index = 0; index < lines.length; index++) {
        const line = lines[index];
        const lineNumber = index + 1;

        if (/\bring-ring\/50\b/.test(line)) {
            violations.push(
                `${filePath}:${lineNumber} uses translucent ring-ring/50; use opaque focus-visible:ring-ring`,
            );
        }

        if (/focus-visible:ring-destructive\/\d+/.test(line)) {
            violations.push(
                `${filePath}:${lineNumber} uses translucent focus-visible:ring-destructive/*; use opaque focus-visible:ring-destructive`,
            );
        }

        if (/\boutline-none\b/.test(line) && !/\b(?:focus-visible:)?outline-transparent\b/.test(line)) {
            violations.push(
                `${filePath}:${lineNumber} strips focus outline with outline-none without a transparent outline fallback for Forced Colors Mode`,
            );
        }
    }

    return violations;
}

void test('app.css OKLCH tokens meet WCAG 2.2 Level AA contrast thresholds in light and dark modes', () => {
    const css = readFileSync(APP_CSS_PATH, 'utf8');
    checkThemeTokens(css);
});

void test('shared UI primitives avoid translucent focus rings and bare outline-none', () => {
    const files = collectUiPrimitiveFiles(UI_DIR);
    assert.ok(files.length > 0, `Expected UI primitive files in ${UI_DIR}`);

    const violations: string[] = [];
    for (const file of files) {
        const relPath = relative(process.cwd(), file);
        const source = readFileSync(file, 'utf8');
        violations.push(...findFocusRingViolations(relPath, source));
    }

    assert.deepEqual(violations, [], `Shared UI primitive focus-ring violations:\n${violations.join('\n')}`);
});

void test('contrast convention catches low-contrast OKLCH tokens and translucent focus rings', () => {
    const brokenCss = readFileSync(APP_CSS_PATH, 'utf8').replace(
        '--input: oklch(0.59 0 0);',
        '--input: oklch(0.922 0 0);',
    );
    assert.throws(() => checkThemeTokens(brokenCss), /light --input on --background contrast/);

    const brokenBaseCss = readFileSync(APP_CSS_PATH, 'utf8').replace(
        '@apply border-border outline-ring;',
        '@apply border-border outline-ring/50;',
    );
    assert.throws(() => checkThemeTokens(brokenBaseCss), /outline-ring\/50/);

    const ringViolations = findFocusRingViolations(
        'red/Input.vue',
        '<input class="focus-visible:ring-ring/50 outline-none" />',
    );
    assert.equal(ringViolations.length, 2);

    const destructiveRingViolations = findFocusRingViolations(
        'red/Button.ts',
        "const cls = 'focus-visible:ring-destructive/20';",
    );
    assert.equal(destructiveRingViolations.length, 1);

    const validViolations = findFocusRingViolations(
        'green/Input.vue',
        '<input class="focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background focus-visible:outline-2 focus-visible:outline-transparent" />',
    );
    assert.deepEqual(validViolations, []);
});
