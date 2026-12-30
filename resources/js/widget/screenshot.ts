export const MAX_SCREENSHOT_BYTES = 5 * 1024 * 1024;

export const ALLOWED_SCREENSHOT_TYPES = ['image/png', 'image/jpeg', 'image/webp'] as const;

export type AllowedScreenshotMime = (typeof ALLOWED_SCREENSHOT_TYPES)[number];

export type ScreenshotValidationError = 'invalidType' | 'tooLarge';

export type ScreenshotValidationResult =
    | { ok: true; mimeType: AllowedScreenshotMime }
    | { ok: false; error: ScreenshotValidationError };

export interface FileLike {
    name: string;
    type: string;
    size: number;
}

const EXTENSION_TO_MIME: Record<string, AllowedScreenshotMime> = {
    png: 'image/png',
    jpg: 'image/jpeg',
    jpeg: 'image/jpeg',
    webp: 'image/webp',
};

export function isAllowedScreenshotMime(value: string): value is AllowedScreenshotMime {
    return (ALLOWED_SCREENSHOT_TYPES as readonly string[]).includes(value);
}

export function validateScreenshotFile(file: FileLike): ScreenshotValidationResult {
    const normalizedType = file.type.trim().toLowerCase();
    const extension = file.name.includes('.') ? (file.name.split('.').pop()?.trim().toLowerCase() ?? '') : '';

    if (normalizedType) {
        if (!isAllowedScreenshotMime(normalizedType)) {
            return { ok: false, error: 'invalidType' };
        }
        if (extension && EXTENSION_TO_MIME[extension] !== normalizedType) {
            return { ok: false, error: 'invalidType' };
        }
    } else if (!extension || !EXTENSION_TO_MIME[extension]) {
        return { ok: false, error: 'invalidType' };
    }

    if (file.size <= 0 || file.size > MAX_SCREENSHOT_BYTES) {
        return { ok: false, error: 'tooLarge' };
    }

    const mimeType = isAllowedScreenshotMime(normalizedType) ? normalizedType : EXTENSION_TO_MIME[extension];
    return { ok: true, mimeType };
}

export function formatFileSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KiB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
}

function extractImageFromItems(items: DataTransferItemList | undefined): File | null {
    if (!items) {
        return null;
    }

    for (const item of Array.from(items)) {
        if (item.kind !== 'file' || !item.type.startsWith('image/')) {
            continue;
        }
        const file = item.getAsFile();
        if (file) {
            return file;
        }
    }

    return null;
}

function extractImageFromFiles(files: FileList | undefined): File | null {
    if (!files) {
        return null;
    }

    return Array.from(files).find((file) => file.type.startsWith('image/')) ?? null;
}

export function extractClipboardImage(clipboardData: DataTransfer | null): File | null {
    if (!clipboardData) {
        return null;
    }

    return extractImageFromItems(clipboardData.items) ?? extractImageFromFiles(clipboardData.files);
}
