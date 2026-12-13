export function invitationToken(fragment: string): string {
    return /^#[a-f0-9]{64}$/.test(fragment) ? fragment.slice(1) : '';
}

let pendingToken = '';

/** Remove the fragment before Inertia initializes or records browser history. */
export function captureInvitationFragment(): void {
    if (window.location.pathname !== '/invitations/accept' || !window.location.hash) return;
    pendingToken = invitationToken(window.location.hash);
    window.history.replaceState(window.history.state, '', '/invitations/accept');
}

export function takeInvitationToken(): string {
    const token = pendingToken;
    pendingToken = '';
    return token;
}

export function inviteDestination(body: unknown): '/login' | '/workspaces' | undefined {
    if (typeof body !== 'object' || body === null || !('next' in body)) {
        return undefined;
    }
    return body.next === '/login' || body.next === '/workspaces' ? body.next : undefined;
}

export function invitationRequest(
    endpoint: string,
    method: 'POST' | 'DELETE',
    csrfToken: string,
    payload?: Record<string, string>,
): Promise<Response> {
    return fetch(endpoint, {
        method,
        mode: 'same-origin',
        credentials: 'same-origin',
        redirect: 'error',
        cache: 'no-store',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-CSRF-TOKEN': csrfToken,
        },
        body: payload === undefined ? undefined : JSON.stringify(payload),
    });
}
