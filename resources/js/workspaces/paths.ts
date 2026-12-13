import { usePage } from '@inertiajs/vue3';

export function useWorkspacePath(): (path: string) => string {
    const page = usePage<{ workspaceBase?: string }>();
    return (path) => `${page.props.workspaceBase ?? ''}${path}`;
}
