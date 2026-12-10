export const FEEDBACK_STATUS = {
    New: 'new',
    InProgress: 'in progress',
    Resolved: 'resolved',
} as const;

export type FeedbackStatus = (typeof FEEDBACK_STATUS)[keyof typeof FEEDBACK_STATUS];
export type FeedbackFilter = FeedbackStatus | 'all';

export interface FeedbackMessage {
    id: number;
    project_id: number;
    message: string;
    email: string | null;
    status: FeedbackStatus;
    created_at: string;
    updated_at: string;
}

export interface Project {
    id: number;
    name: string;
    created_at: string;
    updated_at: string;
}

export interface ProjectOrigin {
    id: number;
    project_id: number;
    origin: string;
    created_at: string;
    updated_at: string;
}