import assert from 'node:assert/strict';
import test from 'node:test';
import { MAX_SCREENSHOT_BYTES, extractClipboardImage, formatFileSize, validateScreenshotFile } from './screenshot.ts';

test('accepts valid PNG, JPEG, and WebP files under 5 MiB', () => {
    assert.deepEqual(validateScreenshotFile({ name: 'bug.png', type: 'image/png', size: 1024 }), {
        ok: true,
        mimeType: 'image/png',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'bug.jpg', type: 'image/jpeg', size: 2048 }), {
        ok: true,
        mimeType: 'image/jpeg',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'bug.webp', type: 'image/webp', size: MAX_SCREENSHOT_BYTES }), {
        ok: true,
        mimeType: 'image/webp',
    });
});

test('rejects unsupported MIME types, SVG files, spoofed extensions, and oversized files', () => {
    assert.deepEqual(validateScreenshotFile({ name: 'xss.svg', type: 'image/svg+xml', size: 120 }), {
        ok: false,
        error: 'invalidType',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'anim.gif', type: 'image/gif', size: 120 }), {
        ok: false,
        error: 'invalidType',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'spoof.jpg', type: 'image/png', size: 512 }), {
        ok: false,
        error: 'invalidType',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'huge.png', type: 'image/png', size: MAX_SCREENSHOT_BYTES + 1 }), {
        ok: false,
        error: 'tooLarge',
    });
    assert.deepEqual(validateScreenshotFile({ name: 'empty.png', type: 'image/png', size: 0 }), {
        ok: false,
        error: 'tooLarge',
    });
});

test('formats file sizes cleanly', () => {
    assert.equal(formatFileSize(512), '512 B');
    assert.equal(formatFileSize(1536), '1.5 KiB');
    assert.equal(formatFileSize(2 * 1024 * 1024), '2.00 MiB');
});

test('extracts pasted image from clipboardData without intercepting plain text', () => {
    const fakeFile = { name: 'pasted.png', type: 'image/png', size: 128 } as File;
    const imageClipboard = {
        items: [{ kind: 'file', type: 'image/png', getAsFile: () => fakeFile }],
        files: [],
    } as unknown as DataTransfer;
    assert.equal(extractClipboardImage(imageClipboard), fakeFile);

    const textClipboard = {
        items: [{ kind: 'string', type: 'text/plain', getAsFile: () => null }],
        files: [],
    } as unknown as DataTransfer;
    assert.equal(extractClipboardImage(textClipboard), null);
});
