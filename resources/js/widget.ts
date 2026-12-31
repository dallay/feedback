import '../css/widget.css';
import { createApp } from 'vue';
import Widget from './pages/Widget.vue';
import type { WidgetAppearance } from './types/feedback';
import { normalizeLocale, setLocale, t } from './widget/i18n';

interface WidgetPageProps {
    projectId: number;
    allowedOrigins: string[];
    appearance: WidgetAppearance;
    turnstileSiteKey?: string | null;
    attachmentsEnabled: boolean;
}

function readRawPagePayload(element: HTMLElement): string | null {
    const scriptSelector = element.id ? `script[data-page="${element.id}"]` : 'script[data-page]';
    const scriptElement = document.querySelector<HTMLScriptElement>(scriptSelector);
    if (scriptElement?.textContent) {
        return scriptElement.textContent;
    }

    return element.dataset.page ?? null;
}

function readWidgetProps(element: HTMLElement): WidgetPageProps | null {
    const rawPage = readRawPagePayload(element);
    if (!rawPage) {
        return null;
    }

    try {
        const parsed = JSON.parse(rawPage) as { props?: Partial<WidgetPageProps> };
        const props = parsed.props;
        if (!props || typeof props.projectId !== 'number' || !Array.isArray(props.allowedOrigins)) {
            return null;
        }

        return {
            projectId: props.projectId,
            allowedOrigins: props.allowedOrigins,
            appearance: props.appearance ?? {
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
            },
            turnstileSiteKey: props.turnstileSiteKey ?? null,
            attachmentsEnabled: props.attachmentsEnabled === true,
        };
    } catch {
        return null;
    }
}

const rootElement = document.getElementById('app');
const locale = normalizeLocale(new URLSearchParams(window.location.search).get('locale'));
setLocale(locale);
document.title = t('widget.title', locale);

if (rootElement) {
    const props = readWidgetProps(rootElement);
    if (props) {
        createApp(Widget, { ...props }).mount(rootElement);
    }
}
