import test from 'node:test';
import { assertRule, message, type Rule, type Violation } from './lib/rules.ts';
import {
    hasAttr,
    lineOf,
    parseSource,
    tagOf,
    vueFiles,
    walk,
    type Node,
    type ParsedFile,
    type SourceFile,
} from './lib/sfc.ts';

const FORMS = '.agents/skills/shadcn-vue/rules/forms.md';
const UI_DIR = 'resources/js/components/ui/';
const CONTROLS = new Set([
    'Input',
    'Textarea',
    'Select',
    'SelectTrigger',
    'Checkbox',
    'RadioGroupItem',
    'Switch',
    'Slider',
    'NativeSelect',
    'InputOTP',
]);

const files = vueFiles();
const appFiles = files.filter((file) => !file.path.startsWith(UI_DIR));
const parse = (file: SourceFile) => parseSource(file.path, file.source);

function eachElement(file: ParsedFile, visit: (node: Node, ancestors: Node[]) => void): void {
    if (!file.template) {
        return;
    }
    walk(file.template, (node, ancestors) => {
        if (tagOf(node)) {
            visit(node, ancestors);
        }
    });
}

const formUsesField: Rule = {
    name: 'forms/form-uses-fieldgroup-and-field',
    convention: FORMS,
    baseline: [
        'resources/js/pages/Auth/AcceptInvitation.vue',
        'resources/js/pages/Dashboard.vue',
        'resources/js/pages/Projects/Show.vue',
        // Embedded widget intentionally uses zero-dependency native HTML controls to keep cold-open bundle compact.
        'resources/js/pages/Widget.vue',
        'resources/js/pages/Workspaces/BetaWaitlist.vue',
        'resources/js/pages/Workspaces/Invitations.vue',
    ],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                if (tagOf(node) !== 'form') {
                    return;
                }
                const tags = new Set<string>();
                const controls: Node[] = [];
                walk(node, (child, ancestors) => {
                    const tag = tagOf(child);
                    if (!tag) {
                        return;
                    }
                    tags.add(tag);
                    if (CONTROLS.has(tag) && !ancestors.some((ancestor) => tagOf(ancestor) === 'Field')) {
                        controls.push(child);
                    }
                });
                if (!tags.has('FieldGroup')) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(FORMS, 'Wrap the fields of this form in <FieldGroup> and <Field>.'),
                    });
                }
                for (const control of controls) {
                    violations.push({
                        path: file.path,
                        line: lineOf(control),
                        message: message(FORMS, `Wrap <${tagOf(control)}> in <Field> inside <FieldGroup>.`),
                    });
                }
            });
        }
        return violations;
    },
};

const fieldValidation: Rule = {
    name: 'forms/field-invalid-and-disabled-controls',
    convention: FORMS,
    baseline: [],
    check: (parsed) => {
        const violations: Violation[] = [];
        for (const file of parsed) {
            eachElement(file, (node) => {
                if (tagOf(node) !== 'Field') {
                    return;
                }
                const invalid = hasAttr(node, 'data-invalid');
                const disabled = hasAttr(node, 'data-disabled');
                if (!invalid && !disabled) {
                    return;
                }
                const elements: Node[] = [];
                walk(node, (child) => {
                    if (tagOf(child)) {
                        elements.push(child);
                    }
                });
                const controls = elements.filter((child) => CONTROLS.has(tagOf(child) ?? ''));
                if (invalid) {
                    if (!controls.some((control) => hasAttr(control, 'aria-invalid'))) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(
                                FORMS,
                                'A field with data-invalid needs aria-invalid on its control, next to the styling attribute.',
                            ),
                        });
                    }
                    if (!elements.some((child) => tagOf(child) === 'FieldError')) {
                        violations.push({
                            path: file.path,
                            line: lineOf(node),
                            message: message(FORMS, 'Show the message with <FieldError> after the control.'),
                        });
                    }
                }
                if (disabled && !controls.some((control) => hasAttr(control, 'disabled'))) {
                    violations.push({
                        path: file.path,
                        line: lineOf(node),
                        message: message(
                            FORMS,
                            'A field with data-disabled needs disabled on its control, next to the styling attribute.',
                        ),
                    });
                }
            });
        }
        return violations;
    },
};

const RULES: Array<{ rule: Rule; red: SourceFile[] }> = [
    {
        rule: formUsesField,
        red: [
            {
                path: 'red/Form.vue',
                source: '<template><form><Input name="a" /><Button>Save</Button></form></template>',
            },
        ],
    },
    {
        rule: fieldValidation,
        red: [
            {
                path: 'red/Field.vue',
                source: '<template><Field data-invalid><Input name="a" /><FieldError>Required</FieldError></Field></template>',
            },
        ],
    },
];

for (const { rule, red } of RULES) {
    void test(rule.name, () => {
        assertRule({ rule, files: appFiles, red, parse });
    });
}
