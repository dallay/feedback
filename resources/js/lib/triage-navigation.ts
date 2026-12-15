const inboxQueries = ['status', 'category', 'search', 'page'] as const;

function queryFor(href: string): URLSearchParams {
    return new URL(href, 'https://triage-navigation.invalid').searchParams;
}

function inboxQuery(source: URLSearchParams, dashboard: boolean): URLSearchParams {
    const query = new URLSearchParams();
    for (const key of inboxQueries) {
        const value = source.get(key);
        if (value) {
            query.set(key, value);
        }
    }
    const days = source.get('days');
    if (dashboard && days) {
        query.set('days', days);
    }
    return query;
}

function withQuery(path: string, query: URLSearchParams): string {
    return query.size ? path + '?' + query.toString() : path;
}

/** Carry list filters, not a return URL, into a report. */
export function triageHref(reportPath: string, inboxHref: string, dashboard: boolean): string {
    const query = inboxQuery(queryFor(inboxHref), dashboard);
    if (dashboard) {
        query.set('from', 'inbox');
    }
    return withQuery(reportPath, query);
}

/** Return only to routes constructed by the workspace, never to a user-supplied path. */
export function triageReturn(reportHref: string, projectPath: string, dashboardPath: string) {
    const source = queryFor(reportHref);
    const dashboard = source.get('from') === 'inbox';
    const href = withQuery(dashboard ? dashboardPath : projectPath, inboxQuery(source, dashboard));
    return { dashboard, href };
}
