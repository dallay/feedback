import assert from 'node:assert/strict';
import test from 'node:test';
import { reactive } from 'vue';
import {
    buttonLabelForLocale,
    buttonPositionStyles,
    buttonRadiusStyle,
    contrastRatio,
    panelThemeStyles,
    resolveWidgetAppearance,
} from './appearance.ts';
import type { WidgetAppearance } from '../types/feedback.ts';

function createAppearance(overrides: Partial<WidgetAppearance> = {}): WidgetAppearance {
    return {
        button_label_en: null,
        button_label_es: null,
        button_background_color: null,
        button_text_color: null,
        button_radius: null,
        button_position: null,
        panel_background_color: null,
        panel_text_color: null,
        panel_accent_color: null,
        panel_width: null,
        ...overrides,
    };
}

void test('preserves current widget defaults when appearance fields are null', () => {
    assert.deepEqual(resolveWidgetAppearance(createAppearance()), {
        button_label_en: null,
        button_label_es: null,
        button_background_color: '#18181b',
        button_text_color: '#ffffff',
        button_radius: 'pill',
        button_position: 'bottom-right',
        panel_background_color: 'var(--background)',
        panel_text_color: 'var(--foreground)',
        panel_accent_color: 'var(--primary)',
        panel_width: 380,
    });
});

void test('maps custom panel colors to semantic tokens without overriding default tokens', async () => {
    const appearanceModule = await import('./appearance.ts');

    assert.equal(typeof appearanceModule.panelThemeStyles, 'function');
    if (typeof appearanceModule.panelThemeStyles !== 'function') {
        return;
    }

    const configuredAppearance = resolveWidgetAppearance(
        createAppearance({
            panel_background_color: '#101010',
            panel_text_color: '#f0f0f0',
            panel_accent_color: '#ff5500',
        }),
    );

    assert.deepEqual(appearanceModule.panelThemeStyles(configuredAppearance), {
        '--background': '#101010',
        '--card': '#101010',
        '--popover': '#101010',
        '--foreground': '#f0f0f0',
        '--card-foreground': '#f0f0f0',
        '--popover-foreground': '#f0f0f0',
        '--muted-foreground': '#f0f0f0',
        '--primary': '#ff5500',
        '--primary-foreground': '#000000',
        '--ring': '#ff5500',
    });
    assert.deepEqual(appearanceModule.panelThemeStyles(resolveWidgetAppearance(createAppearance())), {});
});

void test('chooses a contrasting text color for the panel accent', async () => {
    const appearanceModule = (await import('./appearance.ts')) as unknown as Record<string, (color: string) => string>;

    assert.equal(typeof appearanceModule.contrastingTextColor, 'function');
    if (typeof appearanceModule.contrastingTextColor !== 'function') {
        return;
    }

    assert.equal(appearanceModule.contrastingTextColor('#202020'), '#ffffff');
    assert.equal(appearanceModule.contrastingTextColor('#ffffff'), '#000000');
    assert.equal(appearanceModule.contrastingTextColor('#ff5500'), '#000000');
    assert.equal(appearanceModule.contrastingTextColor('var(--primary)'), 'var(--primary-foreground)');
});

void test('prefers the custom button label for the active locale', () => {
    const appearance = resolveWidgetAppearance(
        createAppearance({ button_label_en: 'Tell us', button_label_es: 'Cuéntanos' }),
    );

    assert.equal(buttonLabelForLocale(appearance, 'en'), 'Tell us');
    assert.equal(buttonLabelForLocale(appearance, 'es'), 'Cuéntanos');
});

void test('creates a structured-clone-safe appearance relay message', async () => {
    const appearanceModule = (await import('./appearance.ts')) as unknown as {
        createWidgetAppearanceMessage?: (appearance: WidgetAppearance) => unknown;
    };

    assert.equal(typeof appearanceModule.createWidgetAppearanceMessage, 'function');
    if (typeof appearanceModule.createWidgetAppearanceMessage !== 'function') {
        return;
    }

    const appearance = reactive(createAppearance({ button_label_en: 'Tell us', panel_width: 420 }));
    const message = appearanceModule.createWidgetAppearanceMessage(appearance);

    assert.doesNotThrow(() => structuredClone(message));
    assert.deepEqual(message, {
        type: 'feedback:appearance',
        appearance: { ...createAppearance({ button_label_en: 'Tell us', panel_width: 420 }) },
    });
});

void test('uses the existing localized button label when a custom label is empty', () => {
    const appearance = resolveWidgetAppearance(
        createAppearance({
            button_label_en: '',
            button_label_es: ' ',
        }),
    );

    assert.equal(buttonLabelForLocale(appearance, 'en'), 'Share feedback');
    assert.equal(buttonLabelForLocale(appearance, 'es'), 'Compartir comentarios');
});

void test('maps each supported button radius to a fixed CSS value', () => {
    assert.equal(buttonRadiusStyle('0'), '0px');
    assert.equal(buttonRadiusStyle('8'), '8px');
    assert.equal(buttonRadiusStyle('16'), '16px');
    assert.equal(buttonRadiusStyle('24'), '24px');
    assert.equal(buttonRadiusStyle('pill'), '9999px');
});

void test('maps each supported button position to fixed viewport offsets', () => {
    assert.deepEqual(buttonPositionStyles('bottom-right'), { bottom: '24px', right: '24px' });
    assert.deepEqual(buttonPositionStyles('bottom-left'), { bottom: '24px', left: '24px' });
    assert.deepEqual(buttonPositionStyles('top-right'), { top: '24px', right: '24px' });
    assert.deepEqual(buttonPositionStyles('top-left'), { top: '24px', left: '24px' });
});

void test('places the preview panel inside the frame from each button corner', async () => {
    const appearance = await import('./appearance.ts');

    assert.equal(typeof appearance.panelPositionStyles, 'function');
    if (typeof appearance.panelPositionStyles !== 'function') {
        return;
    }

    assert.deepEqual(appearance.panelPositionStyles('bottom-right'), { bottom: '76px', right: '24px' });
    assert.deepEqual(appearance.panelPositionStyles('bottom-left'), { bottom: '76px', left: '24px' });
    assert.deepEqual(appearance.panelPositionStyles('top-right'), { top: '76px', right: '24px' });
    assert.deepEqual(appearance.panelPositionStyles('top-left'), { top: '76px', left: '24px' });
});

void test('computes WCAG 2.2 relative-luminance contrast ratios for hex pairs', () => {
    assert.equal(contrastRatio('#000000', '#ffffff'), 21);
    assert.equal(contrastRatio('#ffffff', '#000000'), 21);
    assert.equal(contrastRatio('#777777', '#777777'), 1);
    assert.equal(contrastRatio('var(--foreground)', '#ffffff'), null);
    assert.equal(contrastRatio('#000000', 'var(--background)'), null);

    const lowRatio = contrastRatio('#e5e5e5', '#ffffff');
    assert.ok(lowRatio !== null && lowRatio < 4.5);
});

void test('falls back to high-contrast foreground colors when tenant button or panel colors fail WCAG thresholds', () => {
    const lightLowContrast = resolveWidgetAppearance(
        createAppearance({
            button_background_color: '#ffffff',
            button_text_color: '#e5e5e5',
            panel_background_color: '#ffffff',
            panel_text_color: '#e5e5e5',
            panel_accent_color: '#e5e5e5',
        }),
    );

    assert.equal(lightLowContrast.button_background_color, '#ffffff');
    assert.equal(lightLowContrast.button_text_color, '#000000');
    assert.equal(lightLowContrast.panel_background_color, '#ffffff');
    assert.equal(lightLowContrast.panel_text_color, '#000000');

    const lightStyles = panelThemeStyles(lightLowContrast);
    assert.equal(lightStyles['--foreground'], '#000000');
    assert.equal(lightStyles['--card-foreground'], '#000000');
    assert.equal(lightStyles['--popover-foreground'], '#000000');
    assert.equal(lightStyles['--muted-foreground'], '#000000');
    assert.equal(lightStyles['--ring'], '#000000');

    const darkLowContrast = resolveWidgetAppearance(
        createAppearance({
            button_background_color: '#111111',
            button_text_color: '#222222',
            panel_background_color: '#111111',
            panel_text_color: '#222222',
            panel_accent_color: '#222222',
        }),
    );

    assert.equal(darkLowContrast.button_text_color, '#ffffff');
    assert.equal(darkLowContrast.panel_text_color, '#ffffff');
    assert.equal(panelThemeStyles(darkLowContrast)['--ring'], '#ffffff');

    // Direct call to panelThemeStyles with unguarded low-contrast colors also enforces 4.5:1 text and 3:1 ring.
    const unguardedStyles = panelThemeStyles({
        ...lightLowContrast,
        panel_background_color: '#ffffff',
        panel_text_color: '#cccccc',
        panel_accent_color: '#dddddd',
    });
    assert.equal(unguardedStyles['--foreground'], '#000000');
    assert.equal(unguardedStyles['--card-foreground'], '#000000');
    assert.equal(unguardedStyles['--muted-foreground'], '#000000');
    assert.equal(unguardedStyles['--ring'], '#000000');

    // Default panel_background_color (null -> var(--background), which is #ffffff in widget.css) also guards low-contrast text/ring.
    const defaultBackgroundLowContrast = resolveWidgetAppearance(
        createAppearance({
            panel_text_color: '#e5e5e5',
            panel_accent_color: '#e5e5e5',
        }),
    );
    assert.equal(defaultBackgroundLowContrast.panel_background_color, 'var(--background)');
    assert.equal(defaultBackgroundLowContrast.panel_text_color, '#000000');
    assert.equal(panelThemeStyles(defaultBackgroundLowContrast)['--ring'], '#000000');

    // Custom dark panel_background_color alone guards effective default text/card/popover/muted tokens.
    const darkBackgroundOnly = resolveWidgetAppearance(
        createAppearance({
            panel_background_color: '#18181b',
        }),
    );
    assert.equal(darkBackgroundOnly.panel_background_color, '#18181b');
    assert.equal(darkBackgroundOnly.panel_text_color, '#ffffff');
    assert.equal(darkBackgroundOnly.panel_accent_color, 'var(--primary)');
    assert.deepEqual(panelThemeStyles(darkBackgroundOnly), {
        '--background': '#18181b',
        '--card': '#18181b',
        '--popover': '#18181b',
        '--foreground': '#ffffff',
        '--card-foreground': '#ffffff',
        '--popover-foreground': '#ffffff',
        '--muted-foreground': '#ffffff',
    });

    // Direct call to panelThemeStyles with custom dark background and unmodified CSS var defaults also guards foreground tokens.
    const directDarkBackgroundOnly = panelThemeStyles({
        ...resolveWidgetAppearance(createAppearance()),
        panel_background_color: '#18181b',
    });
    assert.equal(directDarkBackgroundOnly['--foreground'], '#ffffff');
    assert.equal(directDarkBackgroundOnly['--card-foreground'], '#ffffff');
    assert.equal(directDarkBackgroundOnly['--popover-foreground'], '#ffffff');
    assert.equal(directDarkBackgroundOnly['--muted-foreground'], '#ffffff');

    // Custom light/mid background alone guards effective default --muted-foreground and --ring when they fail WCAG thresholds.
    const lightGrayBackgroundOnly = resolveWidgetAppearance(
        createAppearance({
            panel_background_color: '#f4f4f5',
        }),
    );
    assert.equal(lightGrayBackgroundOnly.panel_text_color, 'var(--foreground)');
    assert.deepEqual(panelThemeStyles(lightGrayBackgroundOnly), {
        '--background': '#f4f4f5',
        '--card': '#f4f4f5',
        '--popover': '#f4f4f5',
        '--muted-foreground': '#000000',
        '--ring': '#000000',
    });
});
