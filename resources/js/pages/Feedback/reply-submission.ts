export interface ReplyFailureCallbacks {
    onError: () => void;
    onHttpException: () => void;
    onNetworkError: () => void;
}

export function replyFailureCallbacks(onFailure: () => void): ReplyFailureCallbacks {
    return { onError: onFailure, onHttpException: onFailure, onNetworkError: onFailure };
}
