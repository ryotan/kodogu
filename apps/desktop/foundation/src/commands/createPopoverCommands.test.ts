import {describe, expect, it, vi} from 'vitest';

import {createPopoverCommands} from './createPopoverCommands';
import type {Invoke} from './Invoke';

// Tauri's `invoke` is generic in its result; a mock records the calls without it.
function fakeInvoke() {
  const mock = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();
  return {mock, invoke: mock as unknown as Invoke};
}

describe('createPopoverCommands', () => {
  it('sends both dimensions to the native resize command', async () => {
    const {mock, invoke} = fakeInvoke();
    mock.mockResolvedValue(undefined);

    await createPopoverCommands(invoke).resize(640, 480);

    expect(mock.mock.calls).toEqual([['resize_popover', {width: 640, height: 480}]]);
  });

  it('propagates a native command failure', async () => {
    const error = new Error('Native resize failed');
    const {mock, invoke} = fakeInvoke();
    mock.mockRejectedValue(error);

    await expect(createPopoverCommands(invoke).resize(640, 480)).rejects.toBe(error);
  });
});
