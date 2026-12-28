import assert from 'node:assert/strict';
import test from 'node:test';
import { formatScreenshotSize, MAX_SCREENSHOT_BYTES, validateScreenshotFile } from './screenshot.ts';

void test('accepts PNG, JPEG, and WebP files up to 5 MiB', () => {
    assert.equal(validateScreenshotFile({ name: 'bug.png', type: 'image/png', size: 1024 }), null);
    assert.equal(validateScreenshotFile({ name: 'bug.jpg', type: 'image/jpeg', size: 2048 }), null);
    assert.equal(validateScreenshotFile({ name: 'bug.JPEG', type: 'image/jpeg', size: 2048 }), null);
    assert.equal(validateScreenshotFile({ name: 'bug.webp', type: 'image/webp', size: MAX_SCREENSHOT_BYTES }), null);
    assert.equal(validateScreenshotFile({ name: 'pasted-image', type: 'image/png', size: 512 }), null);
});

void test('rejects SVG, unsupported MIME types, spoofed extensions, and empty files', () => {
    assert.equal(validateScreenshotFile({ name: 'vector.svg', type: 'image/svg+xml', size: 512 }), 'unsupportedType');
    assert.equal(validateScreenshotFile({ name: 'anim.gif', type: 'image/gif', size: 512 }), 'unsupportedType');
    assert.equal(validateScreenshotFile({ name: 'spoof.svg', type: 'image/png', size: 512 }), 'unsupportedType');
    assert.equal(validateScreenshotFile({ name: 'spoof.jpg', type: 'image/png', size: 512 }), 'unsupportedType');
    assert.equal(validateScreenshotFile({ name: 'empty.png', type: 'image/png', size: 0 }), 'unsupportedType');
});

void test('rejects files larger than 5 MiB', () => {
    assert.equal(
        validateScreenshotFile({ name: 'huge.png', type: 'image/png', size: MAX_SCREENSHOT_BYTES + 1 }),
        'tooLarge',
    );
});

void test('formats file sizes cleanly', () => {
    assert.equal(formatScreenshotSize(512), '512 B');
    assert.equal(formatScreenshotSize(1536), '1.5 KB');
    assert.equal(formatScreenshotSize(2 * 1024 * 1024), '2.00 MB');
});
