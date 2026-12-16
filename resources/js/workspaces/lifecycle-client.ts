import { ref } from 'vue';
import { router } from '@inertiajs/vue3';

const errors = {
    last_owner: 'workspaceLifecycle.lastOwner',
    members_remain: 'workspaceLifecycle.membersRemain',
    invalid_password: 'workspaceLifecycle.invalidPassword',
    not_found: 'workspaceLifecycle.notFound',
    invalid_input: 'workspaceLifecycle.invalidInput',
} as const;

export function useLifecycleRequest(csrfToken: string) {
    const busy = ref(false);
    const error = ref<(typeof errors)[keyof typeof errors] | 'workspaceLifecycle.error'>();
    async function submit(endpoint: string, payload: Record<string, string | number> = {}) {
        if (busy.value) return;
        busy.value = true;
        error.value = undefined;
        try {
            const response = await fetch(endpoint, {
                method: 'POST',
                credentials: 'same-origin',
                redirect: 'error',
                headers: {
                    Accept: 'application/json',
                    'Content-Type': 'application/json',
                    'X-CSRF-TOKEN': csrfToken,
                },
                body: JSON.stringify(payload),
            });
            const body: { code?: string; redirect?: string } = await response.json();
            if (!response.ok) {
                error.value = Object.hasOwn(errors, body.code ?? '')
                    ? errors[body.code as keyof typeof errors]
                    : 'workspaceLifecycle.error';
                return;
            }
            if (
                body.redirect &&
                /^\/(?:workspaces(?:\/archived)?|w\/[a-z0-9-]+(?:\/dashboard|\/settings)?)$/.test(body.redirect)
            ) {
                router.visit(body.redirect);
            } else {
                router.reload();
            }
        } catch {
            error.value = 'workspaceLifecycle.error';
        } finally {
            busy.value = false;
        }
    }
    return { submit, busy, error };
}
