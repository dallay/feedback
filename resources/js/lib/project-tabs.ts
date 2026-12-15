const projectTabs = ['feedback', 'installation', 'appearance', 'webhooks'] as const;

export type ProjectTab = (typeof projectTabs)[number];

export function isProjectTab(value: unknown): value is ProjectTab {
    return projectTabs.some((tab) => tab === value);
}

function parseUrl(href: string): URL {
    return new URL(href, 'https://project-tabs.invalid');
}

/** Resolve supported tabs and legacy bookmarks without granting access to webhooks. */
export function projectTabForUrl(href: string, canManageWebhooks: boolean): ProjectTab {
    const url = parseUrl(href);
    const requested = url.searchParams.get('tab');
    if (isProjectTab(requested)) {
        return requested === 'webhooks' && !canManageWebhooks ? 'feedback' : requested;
    }
    if (url.hash === '#project-origins') {
        return 'installation';
    }
    return canManageWebhooks && url.searchParams.get('deliveries') === 'failed' ? 'webhooks' : 'feedback';
}

/** Build a same-application link and keep the project's feedback filters. */
export function projectTabHref(href: string, tab: ProjectTab): string {
    const url = parseUrl(href);
    if (tab === 'feedback') {
        url.searchParams.delete('tab');
        url.searchParams.delete('deliveries');
        url.searchParams.delete('delivery_page');
    } else {
        url.searchParams.set('tab', tab);
    }
    return url.pathname + url.search;
}
