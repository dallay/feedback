export const MAX_SCREENSHOT_BYTES = 5 * 1024 * 1024;

export const ALLOWED_SCREENSHOT_MIME_TYPES = ['image/png', 'image/jpeg', 'image/webp'] as const;

export type AllowedScreenshotMimeType = (typeof ALLOWED_SCREENSHOT_MIME_TYPES)[number];

export type ScreenshotValidationError = 'unsupportedType' | 'tooLarge';

export interface ScreenshotFileLike {
    name: string;
    type: string;
    size: number;
}

const MIME_EXTENSIONS: Record<AllowedScreenshotMimeType, readonly string[]> = {
    'image/png': ['png'],
    'image/jpeg': ['jpg', 'jpeg'],
    'image/webp': ['webp'],
};

function isAllowedScreenshotMimeType(value: string): value is AllowedScreenshotMimeType {
    return (ALLOWED_SCREENSHOT_MIME_TYPES as readonly string[]).includes(value);
}

function fileExtension(filename: string): string | null {
    const base = filename.split(/[\\/]/).at(-1) ?? filename;
    const dotIndex = base.lastIndexOf('.');
    if (dotIndex <= 0 || dotIndex === base.length - 1) {
        return null;
    }
    return base.slice(dotIndex + 1).toLowerCase();
}

export function validateScreenshotFile(file: ScreenshotFileLike): ScreenshotValidationError | null {
    const normalizedType = file.type.split(';', 1)[0]?.trim().toLowerCase() ?? '';
    if (!isAllowedScreenshotMimeType(normalizedType)) {
        return 'unsupportedType';
    }

    const extension = fileExtension(file.name);
    if (extension !== null && !MIME_EXTENSIONS[normalizedType].includes(extension)) {
        return 'unsupportedType';
    }

    if (!Number.isFinite(file.size) || file.size <= 0) {
        return 'unsupportedType';
    }

    if (file.size > MAX_SCREENSHOT_BYTES) {
        return 'tooLarge';
    }

    return null;
}

export function formatScreenshotSize(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes < 0) {
        return '0 B';
    }
    if (bytes < 1024) {
        return `${Math.round(bytes)} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
