import { FEEDBACK_CATEGORY_VALUES, type FeedbackCategory, type FeedbackCategoryFilter } from '../types/feedback.ts';

export function isFeedbackCategory(value: unknown): value is FeedbackCategory {
    return typeof value === 'string' && FEEDBACK_CATEGORY_VALUES.includes(value as FeedbackCategory);
}

export function isFeedbackCategoryFilter(value: unknown): value is FeedbackCategoryFilter {
    return value === 'all' || value === 'uncategorized' || isFeedbackCategory(value);
}
