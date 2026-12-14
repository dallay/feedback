import { computed } from 'vue';
import { usePage } from '@inertiajs/vue3';

interface WorkspaceLabel {
    slug: string;
    name: string;
}

interface WorkspaceNavigation {
    active: WorkspaceLabel | null;
    items: WorkspaceLabel[];
    account: { name: string; email: string };
}

export function useWorkspaceNavigation() {
    const page = usePage<{ workspaceNavigation?: WorkspaceNavigation }>();
    return computed(() => page.props.workspaceNavigation);
}
