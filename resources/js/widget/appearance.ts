import type { Locale } from '../i18n.ts';
import {
    BUTTON_POSITION_VALUES,
    BUTTON_RADIUS_VALUES,
    type ButtonPosition,
    type ButtonRadius,
    type WidgetAppearance,
} from '../types/feedback.ts';

export interface ResolvedWidgetAppearance {
    button_label_en: string | null;
    button_label_es: string | null;
    button_background_color: string;
    button_text_color: string;
    button_radius: ButtonRadius;
    button_position: ButtonPosition;
    panel_background_color: string;
    panel_text_color: string;
    panel_accent_color: string;
    panel_width: number;
}

interface PositionStyles {
    top?: string;
    right?: string;
    bottom?: string;
    left?: string;
}

type PanelThemeStyles = Partial<
    Record<
        | '--background'
        | '--card'
        | '--popover'
        | '--foreground'
        | '--card-foreground'
        | '--popover-foreground'
        | '--muted-foreground'
        | '--primary'
        | '--primary-foreground'
        | '--ring',
        string
    >
>;

const DEFAULT_APPEARANCE: ResolvedWidgetAppearance = {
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
};

const radiusStyles: Record<ButtonRadius, string> = {
    '0': '0px',
    '8': '8px',
    '16': '16px',
    '24': '24px',
    pill: '9999px',
};

const positionStyles: Record<ButtonPosition, PositionStyles> = {
    'bottom-right': { bottom: '24px', right: '24px' },
    'bottom-left': { bottom: '24px', left: '24px' },
    'top-right': { top: '24px', right: '24px' },
    'top-left': { top: '24px', left: '24px' },
};

const panelOffsets: Record<ButtonPosition, PositionStyles> = {
    'bottom-right': { bottom: '76px', right: '24px' },
    'bottom-left': { bottom: '76px', left: '24px' },
    'top-right': { top: '76px', right: '24px' },
    'top-left': { top: '76px', left: '24px' },
};

const buttonLabels: Record<Locale, string> = {
    en: 'Share feedback',
    es: 'Compartir comentarios',
};

function isColor(value: string | null | undefined): value is string {
    return typeof value === 'string' && /^#[\da-f]{6}$/i.test(value);
}

function relativeLuminance(color: string): number {
    const channelLuminance = (channel: number): number => {
        const normalized = channel / 255;
        return normalized <= 0.04045 ? normalized / 12.92 : ((normalized + 0.055) / 1.055) ** 2.4;
    };
    const red = channelLuminance(Number.parseInt(color.slice(1, 3), 16));
    const green = channelLuminance(Number.parseInt(color.slice(3, 5), 16));
    const blue = channelLuminance(Number.parseInt(color.slice(5, 7), 16));

    return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

export function contrastRatio(foreground: string, background: string): number | null {
    if (!isColor(foreground) || !isColor(background)) {
        return null;
    }

    const foregroundLuminance = relativeLuminance(foreground);
    const backgroundLuminance = relativeLuminance(background);
    const lighter = Math.max(foregroundLuminance, backgroundLuminance);
    const darker = Math.min(foregroundLuminance, backgroundLuminance);

    return (lighter + 0.05) / (darker + 0.05);
}

export function contrastingTextColor(backgroundColor: string): string {
    if (!isColor(backgroundColor)) {
        return 'var(--primary-foreground)';
    }

    return relativeLuminance(backgroundColor) > 0.179 ? '#000000' : '#ffffff';
}

function ensureContrastColor(foreground: string, background: string, minRatio: number): string {
    const ratio = contrastRatio(foreground, background);
    if (ratio !== null && ratio < minRatio) {
        return contrastingTextColor(background);
    }

    return foreground;
}

function isButtonRadius(value: string | null | undefined): value is ButtonRadius {
    return typeof value === 'string' && BUTTON_RADIUS_VALUES.some((radius) => radius === value);
}

function isButtonPosition(value: string | null | undefined): value is ButtonPosition {
    return typeof value === 'string' && BUTTON_POSITION_VALUES.some((position) => position === value);
}

const DEFAULT_PANEL_BACKGROUND_HEX = '#ffffff';
const DEFAULT_PANEL_TEXT_HEX = '#0a0a0a';
const DEFAULT_PANEL_MUTED_TEXT_HEX = '#737373';
const DEFAULT_PANEL_RING_HEX = '#a1a1a1';

export function panelThemeStyles(appearance: ResolvedWidgetAppearance): PanelThemeStyles {
    const styles: PanelThemeStyles = {};
    const hasCustomPanelBackground = isColor(appearance.panel_background_color);
    const panelContrastBackground = hasCustomPanelBackground
        ? appearance.panel_background_color
        : DEFAULT_PANEL_BACKGROUND_HEX;

    if (hasCustomPanelBackground) {
        styles['--background'] = appearance.panel_background_color;
        styles['--card'] = appearance.panel_background_color;
        styles['--popover'] = appearance.panel_background_color;
    }

    if (isColor(appearance.panel_text_color)) {
        const panelTextColor = ensureContrastColor(appearance.panel_text_color, panelContrastBackground, 4.5);
        styles['--foreground'] = panelTextColor;
        styles['--card-foreground'] = panelTextColor;
        styles['--popover-foreground'] = panelTextColor;
        styles['--muted-foreground'] = panelTextColor;
    } else if (hasCustomPanelBackground) {
        if ((contrastRatio(DEFAULT_PANEL_TEXT_HEX, panelContrastBackground) ?? 0) < 4.5) {
            const fallbackTextColor = contrastingTextColor(panelContrastBackground);
            styles['--foreground'] = fallbackTextColor;
            styles['--card-foreground'] = fallbackTextColor;
            styles['--popover-foreground'] = fallbackTextColor;
            styles['--muted-foreground'] = fallbackTextColor;
        } else if ((contrastRatio(DEFAULT_PANEL_MUTED_TEXT_HEX, panelContrastBackground) ?? 0) < 4.5) {
            styles['--muted-foreground'] = contrastingTextColor(panelContrastBackground);
        }
    }

    if (isColor(appearance.panel_accent_color)) {
        styles['--primary'] = appearance.panel_accent_color;
        styles['--primary-foreground'] = contrastingTextColor(appearance.panel_accent_color);
        styles['--ring'] = ensureContrastColor(appearance.panel_accent_color, panelContrastBackground, 3);
    } else if (hasCustomPanelBackground && (contrastRatio(DEFAULT_PANEL_RING_HEX, panelContrastBackground) ?? 0) < 3) {
        styles['--ring'] = contrastingTextColor(panelContrastBackground);
    }

    return styles;
}

function buttonLabel(value: string | null): string | null {
    if (value === null || value.trim() === '' || Array.from(value).length > 40) {
        return null;
    }

    return value;
}

export function resolveWidgetAppearance(appearance: WidgetAppearance | null): ResolvedWidgetAppearance {
    const values: Partial<WidgetAppearance> = appearance ?? {};
    const buttonBackgroundColor = isColor(values.button_background_color)
        ? values.button_background_color
        : DEFAULT_APPEARANCE.button_background_color;
    const rawButtonTextColor = isColor(values.button_text_color)
        ? values.button_text_color
        : DEFAULT_APPEARANCE.button_text_color;
    const buttonTextColor = ensureContrastColor(rawButtonTextColor, buttonBackgroundColor, 4.5);
    const buttonRadius = values.button_radius;
    const buttonPosition = values.button_position;
    const panelBackgroundColor = isColor(values.panel_background_color)
        ? values.panel_background_color
        : DEFAULT_APPEARANCE.panel_background_color;
    const hasCustomPanelBackground = isColor(panelBackgroundColor);
    const panelContrastBackground = hasCustomPanelBackground ? panelBackgroundColor : DEFAULT_PANEL_BACKGROUND_HEX;
    const panelTextColor = isColor(values.panel_text_color)
        ? ensureContrastColor(values.panel_text_color, panelContrastBackground, 4.5)
        : hasCustomPanelBackground && (contrastRatio(DEFAULT_PANEL_TEXT_HEX, panelContrastBackground) ?? 0) < 4.5
          ? contrastingTextColor(panelContrastBackground)
          : DEFAULT_APPEARANCE.panel_text_color;
    const panelAccentColor = values.panel_accent_color;

    return {
        button_label_en: buttonLabel(values.button_label_en ?? null),
        button_label_es: buttonLabel(values.button_label_es ?? null),
        button_background_color: buttonBackgroundColor,
        button_text_color: buttonTextColor,
        button_radius: isButtonRadius(buttonRadius) ? buttonRadius : DEFAULT_APPEARANCE.button_radius,
        button_position: isButtonPosition(buttonPosition) ? buttonPosition : DEFAULT_APPEARANCE.button_position,
        panel_background_color: panelBackgroundColor,
        panel_text_color: panelTextColor,
        panel_accent_color: isColor(panelAccentColor) ? panelAccentColor : DEFAULT_APPEARANCE.panel_accent_color,
        panel_width:
            typeof values.panel_width === 'number' &&
            Number.isInteger(values.panel_width) &&
            values.panel_width >= 320 &&
            values.panel_width <= 520
                ? values.panel_width
                : DEFAULT_APPEARANCE.panel_width,
    };
}

export function createWidgetAppearanceMessage(appearance: WidgetAppearance) {
    return {
        type: 'feedback:appearance' as const,
        appearance: { ...appearance },
    };
}

export function buttonLabelForLocale(appearance: ResolvedWidgetAppearance, locale: Locale): string {
    const customLabel = locale === 'es' ? appearance.button_label_es : appearance.button_label_en;

    return customLabel?.trim() || buttonLabels[locale];
}

export function buttonRadiusStyle(radius: ButtonRadius): string {
    return radiusStyles[radius];
}

export function buttonPositionStyles(position: ButtonPosition): PositionStyles {
    return { ...positionStyles[position] };
}

export function panelPositionStyles(position: ButtonPosition): PositionStyles {
    return { ...panelOffsets[position] };
}
