import { expect, test } from './owner-auth.js';
import { assertRoomyComposerKeyboardReachable } from './widget-host.js';

test('roomy composer stays keyboard reachable at 390px', async ({ page }) => {
    // Step 1: Verify the roomy composer expands above the default height and stays keyboard-reachable on mobile.
    const { defaultHeight, roomyHeight } = await assertRoomyComposerKeyboardReachable(page, {
        width: 390,
        height: 560,
    });
    expect(roomyHeight).toBeGreaterThan(defaultHeight);
    expect(roomyHeight).toBeGreaterThanOrEqual(96);
});
