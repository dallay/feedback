export const FEEDBACK_STATUS = {
    New: 'new',
    InProgress: 'in progress',
    Resolved: 'resolved',
} as const;

export type FeedbackStatus = (typeof FEEDBACK_STATUS)[keyof typeof FEEDBACK_STATUS];
export type FeedbackFilter = FeedbackStatus | 'all';

export const FEEDBACK_REPLY_STATUS = {
    Queued: 'queued',
    Sent: 'sent',
    Failed: 'failed',
} as const;

export type FeedbackReplyStatus = (typeof FEEDBACK_REPLY_STATUS)[keyof typeof FEEDBACK_REPLY_STATUS];

export const FEEDBACK_CATEGORY_VALUES = ['bug', 'feature', 'question', 'praise'] as const;
export type FeedbackCategory = (typeof FEEDBACK_CATEGORY_VALUES)[number];
export type FeedbackCategoryFilter = FeedbackCategory | 'all' | 'uncategorized';

export const BUTTON_RADIUS_VALUES = ['0', '8', '16', '24', 'pill'] as const;
export type ButtonRadius = (typeof BUTTON_RADIUS_VALUES)[number];

export const BUTTON_POSITION_VALUES = ['bottom-right', 'bottom-left', 'top-right', 'top-left'] as const;
export type ButtonPosition = (typeof BUTTON_POSITION_VALUES)[number];

export interface WidgetAppearance {
    button_label_en: string | null;
    button_label_es: string | null;
    button_background_color: string | null;
    button_text_color: string | null;
    button_radius: string | null;
    button_position: string | null;
    panel_background_color: string | null;
    panel_text_color: string | null;
    panel_accent_color: string | null;
    panel_width: number | null;
}

export interface ReproductionContext {
    page_path: string | null;
    app_version: string | null;
    viewport: {
        width: number;
        height: number;
    } | null;
}

export interface FeedbackAttachment {
    id: number;
    mime_type: 'image/png' | 'image/jpeg' | 'image/webp';
    byte_size: number;
    width: number;
    height: number;
    created_at: string;
    pending_deletion: boolean;
}

export interface FeedbackMessage {
    id: number;
    project_id: number;
    project_name?: string;
    canonical_feedback_id: number | null;
    message: string;
    category: FeedbackCategory | null;
    email: string | null;
    reply_consent_at: string | null;
    external_issue_url: string | null;
    status: FeedbackStatus;
    created_at: string;
    updated_at: string;
}

export interface FeedbackReply {
    id: number;
    feedback_id: number;
    to_email: string;
    subject: string;
    body: string;
    status: FeedbackReplyStatus;
    provider_message_id: string | null;
    failure_detail: string | null;
    delivery_started_at: string | null;
    sent_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface FeedbackPagination {
    currentPage: number;
    lastPage: number;
    perPage: number;
    total: number;
    previousUrl: string | null;
    nextUrl: string | null;
}

export interface FeedbackNote {
    id: number;
    feedback_id: number;
    body: string;
    created_at: string;
    updated_at: string;
}

export interface FeedbackStatusEvent {
    id: number;
    feedback_id: number;
    previous_status: FeedbackStatus;
    new_status: FeedbackStatus;
    created_at: string;
    updated_at: string;
}

export type WebhookDeliveryStatus = 'queued' | 'delivered' | 'failed';

export interface ProjectWebhook {
    id: number;
    project_id: number;
    endpoint_url: string;
    active: boolean;
}

export interface WebhookDelivery {
    id: number;
    project_id: number;
    feedback_id: number;
    event_type: 'feedback.submitted' | 'feedback.status_changed';
    category: FeedbackCategory | null;
    previous_status: FeedbackStatus | null;
    status: FeedbackStatus;
    delivery_status: WebhookDeliveryStatus;
    attempts: number;
    failure_detail: string | null;
    created_at: string;
    delivered_at: string | null;
}

export interface ProjectTrackers {
    github_repository: string | null;
    linear_workspace: string | null;
    linear_team_key: string | null;
}

export interface Project extends WidgetAppearance, ProjectTrackers {
    id: number;
    name: string;
    created_at: string;
    updated_at: string;
}

export interface ProjectOrigin {
    id: number;
    project_id: number;
    origin: string;
    last_seen_at: string | null;
    created_at: string;
    updated_at: string;
}
