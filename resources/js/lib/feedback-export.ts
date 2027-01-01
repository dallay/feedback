import type { FeedbackCategoryFilter, FeedbackFilter } from '@/types/feedback';

export type FeedbackExportFormat = 'csv' | 'json';

export interface FeedbackExportFilters {
    status: FeedbackFilter;
    category: FeedbackCategoryFilter;
    search: string;
}

export function feedbackExportUrl(path: string, format: FeedbackExportFormat, filters: FeedbackExportFilters): string {
    const params = new URLSearchParams();
    params.set('format', format);

    if (filters.status !== 'all') {
        params.set('status', filters.status);
    }
    if (filters.category !== 'all') {
        params.set('category', filters.category);
    }
    const trimmedSearch = filters.search.trim();
    if (trimmedSearch !== '') {
        params.set('search', trimmedSearch);
    }

    return `${path}?${params.toString()}`;
}
