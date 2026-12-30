export type StatusUpdateErrorKey = 'feedback.statusRateLimited' | 'feedback.statusUpdateFailed';

export interface StatusUpdateResponse {
    status: number;
}

export interface StatusUpdateCallbacks {
    onStart: () => void;
    onSuccess: () => void;
    onError: () => void;
    onHttpException: (response: StatusUpdateResponse) => false;
    onNetworkError: () => false;
    onFinish: () => void;
}

export interface StatusUpdateHandlers {
    setPending: (pending: boolean) => void;
    setError: (errorKey: StatusUpdateErrorKey | null) => void;
}

export function statusErrorKeyForHttpStatus(status: number): StatusUpdateErrorKey {
    return status === 429 ? 'feedback.statusRateLimited' : 'feedback.statusUpdateFailed';
}

export function createStatusUpdateCallbacks(handlers: StatusUpdateHandlers): StatusUpdateCallbacks {
    return {
        onStart: () => {
            handlers.setPending(true);
            handlers.setError(null);
        },
        onSuccess: () => {
            handlers.setError(null);
        },
        onError: () => {
            handlers.setError('feedback.statusUpdateFailed');
        },
        onHttpException: (response) => {
            handlers.setError(statusErrorKeyForHttpStatus(response.status));
            return false;
        },
        onNetworkError: () => {
            handlers.setError('feedback.statusUpdateFailed');
            return false;
        },
        onFinish: () => {
            handlers.setPending(false);
        },
    };
}
