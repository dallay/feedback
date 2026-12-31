<script setup lang="ts">
import { computed, ref, type CSSProperties } from 'vue';
import { useForm } from '@inertiajs/vue3';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import {
    Field,
    FieldDescription,
    FieldError,
    FieldGroup,
    FieldLabel,
    FieldLegend,
    FieldSet,
} from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import {
    BUTTON_POSITION_VALUES,
    BUTTON_RADIUS_VALUES,
    type ButtonPosition,
    type ButtonRadius,
    type Project,
    type WidgetAppearance,
} from '@/types/feedback';
import { currentLocale, t, translateFieldError, type FieldError as FieldErrorKey } from '@/i18n';
import {
    buttonLabelForLocale,
    panelPositionStyles,
    buttonPositionStyles,
    buttonRadiusStyle,
    contrastingTextColor,
    resolveWidgetAppearance,
} from '@/widget/appearance';
import { useWorkspacePath } from '@/workspaces/paths';

const workspacePath = useWorkspacePath();

const props = defineProps<{ project: Project }>();

type TextAppearanceField = Exclude<keyof WidgetAppearance, 'button_radius' | 'button_position' | 'panel_width'>;

const initialAppearance = resolveWidgetAppearance(props.project);
const form = useForm({
    button_label_en: initialAppearance.button_label_en ?? '',
    button_label_es: initialAppearance.button_label_es ?? '',
    button_background_color: initialAppearance.button_background_color,
    button_text_color: initialAppearance.button_text_color,
    button_radius: initialAppearance.button_radius,
    button_position: initialAppearance.button_position,
    panel_background_color: props.project.panel_background_color,
    panel_text_color: props.project.panel_text_color,
    panel_accent_color: props.project.panel_accent_color,
    panel_width: initialAppearance.panel_width,
});

const saved = ref(false);
const previewAppearance = computed(() => resolveWidgetAppearance(form));
const previewButtonStyle = computed<CSSProperties>(() => ({
    position: 'absolute',
    ...buttonPositionStyles(previewAppearance.value.button_position),
    borderRadius: buttonRadiusStyle(previewAppearance.value.button_radius),
    backgroundColor: previewAppearance.value.button_background_color,
    color: previewAppearance.value.button_text_color,
}));
const previewPanelStyle = computed<CSSProperties>(() => {
    const position = previewAppearance.value.button_position;

    return {
        position: 'absolute',
        ...panelPositionStyles(position),
        width: `min(${previewAppearance.value.panel_width}px, calc(100% - 32px))`,
        maxHeight: 'calc(100% - 72px)',
        overflow: 'hidden',
        backgroundColor: previewAppearance.value.panel_background_color,
        color: previewAppearance.value.panel_text_color,
        borderColor: previewAppearance.value.panel_accent_color,
    };
});
const previewPanelActionStyle = computed<CSSProperties>(() => ({
    backgroundColor: previewAppearance.value.panel_accent_color,
    color: contrastingTextColor(previewAppearance.value.panel_accent_color),
}));

const errorTranslations: Record<keyof WidgetAppearance, FieldErrorKey> = {
    button_label_en: 'appearanceLabel',
    button_label_es: 'appearanceLabel',
    button_background_color: 'appearanceColor',
    button_text_color: 'appearanceColor',
    button_radius: 'appearanceRadius',
    button_position: 'appearancePosition',
    panel_background_color: 'appearanceColor',
    panel_text_color: 'appearanceColor',
    panel_accent_color: 'appearanceColor',
    panel_width: 'appearanceWidth',
};

function colorInputValue(value: string | null, fallback: string): string {
    return value !== null && /^#[\da-f]{6}$/i.test(value) ? value : fallback;
}

function errorFor(field: keyof WidgetAppearance): string {
    return form.errors[field] ? translateFieldError(errorTranslations[field]) : '';
}

function updateTextField(field: TextAppearanceField, value: unknown): void {
    form[field] = String(value ?? '');
    saved.value = false;
}

function updateButtonRadius(value: unknown): void {
    const radius = BUTTON_RADIUS_VALUES.find((option) => option === value);

    if (radius) {
        form.button_radius = radius;
        saved.value = false;
    }
}

function updateButtonPosition(value: unknown): void {
    const position = BUTTON_POSITION_VALUES.find((option) => option === value);

    if (position) {
        form.button_position = position;
        saved.value = false;
    }
}

function updatePanelWidth(value: unknown): void {
    if (String(value).trim() === '') {
        return;
    }

    const width = Number(value);
    if (Number.isInteger(width)) {
        form.panel_width = width;
        saved.value = false;
    }
}

function saveAppearance(): void {
    saved.value = false;
    form.patch(workspacePath(`/projects/${props.project.id}/appearance`), {
        preserveScroll: true,
        onSuccess: () => {
            saved.value = true;
        },
    });
}
</script>

<template>
    <section class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(20rem,0.8fr)]">
        <Card>
            <CardHeader>
                <CardTitle>{{ t('appearance.title') }}</CardTitle>
                <CardDescription>{{ t('appearance.description') }}</CardDescription>
            </CardHeader>
            <form @submit.prevent="saveAppearance">
                <CardContent class="flex flex-col gap-6">
                    <FieldSet>
                        <FieldLegend>{{ t('appearance.buttonSection') }}</FieldLegend>
                        <FieldGroup class="grid gap-4 sm:grid-cols-2">
                            <Field :data-invalid="errorFor('button_label_en') ? 'true' : undefined">
                                <FieldLabel for="button-label-en">{{ t('appearance.labelEnglish') }}</FieldLabel>
                                <Input
                                    id="button-label-en"
                                    maxlength="40"
                                    :model-value="form.button_label_en"
                                    :aria-invalid="Boolean(errorFor('button_label_en'))"
                                    @update:model-value="updateTextField('button_label_en', $event)"
                                />
                                <FieldError v-if="errorFor('button_label_en')"
                                    >{{ errorFor('button_label_en') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('button_label_es') ? 'true' : undefined">
                                <FieldLabel for="button-label-es">{{ t('appearance.labelSpanish') }}</FieldLabel>
                                <Input
                                    id="button-label-es"
                                    maxlength="40"
                                    :model-value="form.button_label_es"
                                    :aria-invalid="Boolean(errorFor('button_label_es'))"
                                    @update:model-value="updateTextField('button_label_es', $event)"
                                />
                                <FieldError v-if="errorFor('button_label_es')"
                                    >{{ errorFor('button_label_es') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('button_background_color') ? 'true' : undefined">
                                <FieldLabel for="button-background-color"
                                    >{{ t('appearance.buttonBackground') }}
                                </FieldLabel>
                                <Input
                                    id="button-background-color"
                                    type="color"
                                    :model-value="form.button_background_color"
                                    :aria-invalid="Boolean(errorFor('button_background_color'))"
                                    @update:model-value="updateTextField('button_background_color', $event)"
                                />
                                <FieldError v-if="errorFor('button_background_color')"
                                    >{{ errorFor('button_background_color') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('button_text_color') ? 'true' : undefined">
                                <FieldLabel for="button-text-color">{{ t('appearance.buttonText') }}</FieldLabel>
                                <Input
                                    id="button-text-color"
                                    type="color"
                                    :model-value="form.button_text_color"
                                    :aria-invalid="Boolean(errorFor('button_text_color'))"
                                    @update:model-value="updateTextField('button_text_color', $event)"
                                />
                                <FieldError v-if="errorFor('button_text_color')"
                                    >{{ errorFor('button_text_color') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('button_radius') ? 'true' : undefined">
                                <FieldLabel for="button-radius">{{ t('appearance.buttonRadius') }}</FieldLabel>
                                <Select :model-value="form.button_radius" @update:model-value="updateButtonRadius">
                                    <SelectTrigger
                                        id="button-radius"
                                        :aria-invalid="Boolean(errorFor('button_radius'))"
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectGroup>
                                            <SelectItem value="0">{{ t('appearance.radiusSquare') }}</SelectItem>
                                            <SelectItem value="8">{{ t('appearance.radius8') }}</SelectItem>
                                            <SelectItem value="16">{{ t('appearance.radius16') }}</SelectItem>
                                            <SelectItem value="24">{{ t('appearance.radius24') }}</SelectItem>
                                            <SelectItem value="pill">{{ t('appearance.radiusPill') }}</SelectItem>
                                        </SelectGroup>
                                    </SelectContent>
                                </Select>
                                <FieldError v-if="errorFor('button_radius')"
                                    >{{ errorFor('button_radius') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('button_position') ? 'true' : undefined">
                                <FieldLabel for="button-position">{{ t('appearance.buttonPosition') }}</FieldLabel>
                                <Select :model-value="form.button_position" @update:model-value="updateButtonPosition">
                                    <SelectTrigger
                                        id="button-position"
                                        :aria-invalid="Boolean(errorFor('button_position'))"
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectGroup>
                                            <SelectItem value="bottom-right"
                                                >{{ t('appearance.positionBottomRight') }}
                                            </SelectItem>
                                            <SelectItem value="bottom-left"
                                                >{{ t('appearance.positionBottomLeft') }}
                                            </SelectItem>
                                            <SelectItem value="top-right"
                                                >{{ t('appearance.positionTopRight') }}
                                            </SelectItem>
                                            <SelectItem value="top-left"
                                                >{{ t('appearance.positionTopLeft') }}
                                            </SelectItem>
                                        </SelectGroup>
                                    </SelectContent>
                                </Select>
                                <FieldError v-if="errorFor('button_position')"
                                    >{{ errorFor('button_position') }}
                                </FieldError>
                            </Field>
                        </FieldGroup>
                    </FieldSet>

                    <FieldSet>
                        <FieldLegend>{{ t('appearance.panelSection') }}</FieldLegend>
                        <FieldGroup class="grid gap-4 sm:grid-cols-2">
                            <Field :data-invalid="errorFor('panel_background_color') ? 'true' : undefined">
                                <FieldLabel for="panel-background-color"
                                    >{{ t('appearance.panelBackground') }}
                                </FieldLabel>
                                <Input
                                    id="panel-background-color"
                                    type="color"
                                    :model-value="colorInputValue(form.panel_background_color, '#ffffff')"
                                    :aria-invalid="Boolean(errorFor('panel_background_color'))"
                                    @update:model-value="updateTextField('panel_background_color', $event)"
                                />
                                <FieldError v-if="errorFor('panel_background_color')"
                                    >{{ errorFor('panel_background_color') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('panel_text_color') ? 'true' : undefined">
                                <FieldLabel for="panel-text-color">{{ t('appearance.panelText') }}</FieldLabel>
                                <Input
                                    id="panel-text-color"
                                    type="color"
                                    :model-value="colorInputValue(form.panel_text_color, '#18181b')"
                                    :aria-invalid="Boolean(errorFor('panel_text_color'))"
                                    @update:model-value="updateTextField('panel_text_color', $event)"
                                />
                                <FieldError v-if="errorFor('panel_text_color')"
                                    >{{ errorFor('panel_text_color') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('panel_accent_color') ? 'true' : undefined">
                                <FieldLabel for="panel-accent-color">{{ t('appearance.panelAccent') }}</FieldLabel>
                                <Input
                                    id="panel-accent-color"
                                    type="color"
                                    :model-value="colorInputValue(form.panel_accent_color, '#202020')"
                                    :aria-invalid="Boolean(errorFor('panel_accent_color'))"
                                    @update:model-value="updateTextField('panel_accent_color', $event)"
                                />
                                <FieldError v-if="errorFor('panel_accent_color')"
                                    >{{ errorFor('panel_accent_color') }}
                                </FieldError>
                            </Field>
                            <Field :data-invalid="errorFor('panel_width') ? 'true' : undefined">
                                <FieldLabel for="panel-width">{{ t('appearance.panelWidth') }}</FieldLabel>
                                <Input
                                    id="panel-width"
                                    type="number"
                                    min="320"
                                    max="520"
                                    step="1"
                                    :model-value="form.panel_width"
                                    :aria-invalid="Boolean(errorFor('panel_width'))"
                                    @update:model-value="updatePanelWidth"
                                />
                                <FieldDescription>{{ t('appearance.panelWidthDescription') }}</FieldDescription>
                                <FieldError v-if="errorFor('panel_width')">{{ errorFor('panel_width') }} </FieldError>
                            </Field>
                        </FieldGroup>
                    </FieldSet>
                </CardContent>
                <CardFooter class="flex flex-wrap items-center gap-3">
                    <Button type="submit" :disabled="form.processing">
                        {{ form.processing ? t('appearance.saving') : t('appearance.save') }}
                    </Button>
                    <p v-if="saved" role="status" class="text-sm text-muted-foreground">{{ t('appearance.saved') }}</p>
                </CardFooter>
            </form>
        </Card>

        <Card>
            <CardHeader>
                <CardTitle>{{ t('appearance.preview') }}</CardTitle>
                <CardDescription>{{ t('appearance.previewDescription') }}</CardDescription>
            </CardHeader>
            <CardContent>
                <div aria-hidden="true" class="relative h-64 overflow-hidden rounded-lg border bg-muted">
                    <div class="absolute rounded-lg border p-4 shadow-lg" :style="previewPanelStyle">
                        <div
                            class="mb-3 border-b pb-2 font-medium"
                            :style="{ borderColor: previewAppearance.panel_accent_color }"
                        >
                            {{ t('widget.title') }}
                        </div>
                        <p class="text-sm">{{ t('widget.description') }}</p>
                        <div class="mt-4 rounded-md px-3 py-2 text-center text-sm" :style="previewPanelActionStyle">
                            {{ t('widget.send') }}
                        </div>
                    </div>
                    <span
                        class="absolute inline-flex items-center justify-center border-0 px-4 py-3 text-sm font-medium shadow-md"
                        :style="previewButtonStyle"
                    >
                        {{ buttonLabelForLocale(previewAppearance, currentLocale) }}
                    </span>
                </div>
            </CardContent>
        </Card>
    </section>
</template>
