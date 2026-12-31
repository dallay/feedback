import type { BadgeVariants } from '../components/ui/badge/index.ts';
import { t, type TranslationKey } from '../i18n.ts';
import { FEEDBACK_STATUS, type FeedbackCategory, type FeedbackFilter, type FeedbackStatus } from '../types/feedback.ts';

const statusKeys: Record<FeedbackStatus, TranslationKey> = {
    [FEEDBACK_STATUS.New]: 'status.new',
    [FEEDBACK_STATUS.InProgress]: 'status.inProgress',
    [FEEDBACK_STATUS.Resolved]: 'status.resolved',
};

const categoryKeys: Record<FeedbackCategory, TranslationKey> = {
    bug: 'category.bug',
    feature: 'category.feature',
    question: 'category.question',
    praise: 'category.praise',
};

export function isFeedbackStatus(status: unknown): status is FeedbackStatus {
    return (
        status === FEEDBACK_STATUS.New || status === FEEDBACK_STATUS.InProgress || status === FEEDBACK_STATUS.Resolved
    );
}

export function isFeedbackFilter(value: unknown): value is FeedbackFilter {
    return value === 'all' || isFeedbackStatus(value);
}

export function statusVariant(status: FeedbackStatus): BadgeVariants['variant'] {
    if (status === FEEDBACK_STATUS.Resolved) {
        return 'secondary';
    }

    return status === FEEDBACK_STATUS.InProgress ? 'outline' : 'default';
}

export function statusLabel(status: FeedbackStatus): string {
    return t(statusKeys[status]);
}

export function categoryLabel(category: FeedbackCategory | null): string {
    return t(category === null ? 'category.uncategorized' : categoryKeys[category]);
}
