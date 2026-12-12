import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import type {ReactElement, ReactNode} from 'react';

import type {PopoverCommands} from '#commands/createPopoverCommands';
import {useAutoResize} from '#hooks/useAutoResize';
import {FoundationContextProvider} from '#hooks/useFoundationContext';
import {fakeFoundationContext} from '#hooks/useFoundationContext.fixture';
import {reportError} from '#reportError';

beforeEach(() => {
  mockResizePopover.mockClear();
  mockReportError.mockClear();
});

vi.mock('#reportError', () => ({reportError: vi.fn()}));

const mockReportError = vi.mocked(reportError);
// The hook receives this in place of the command that calls Tauri.
const mockResizePopover = vi.fn<PopoverCommands['resize']>().mockResolvedValue(undefined);

// Built once, as the foundation builds its context once: a context built on every render would give the hook a new
// command each time.
const context = fakeFoundationContext({popoverCommands: {resize: mockResizePopover}});

function WithContext({children}: {children: ReactNode}): ReactElement {
  return <FoundationContextProvider context={context}>{children}</FoundationContextProvider>;
}

// Simulates the popover layout: outer (viewport) > scroll area > content (ref).
function TestComponent({contentHeight}: {contentHeight: number}): ReactElement {
  return (
    <WithContext>
      <ResizingContent contentHeight={contentHeight} />
    </WithContext>
  );
}

function ResizingContent({contentHeight}: {contentHeight: number}): ReactElement {
  const {resizeCallbackRef} = useAutoResize();
  return (
    <div style={{height: 500, display: 'flex', flexDirection: 'column'}}>
      <div style={{height: 40, flexShrink: 0}}>header</div>
      <div style={{flex: 1, overflow: 'auto', minHeight: 0}}>
        <div data-testid='content' ref={resizeCallbackRef} style={{height: contentHeight}} />
      </div>
      <div style={{height: 40, flexShrink: 0}}>footer</div>
    </div>
  );
}

// Wait two animation frames — the hook schedules resize via requestAnimationFrame,
// so two frames guarantees any pending observer→RAF cycle has completed.
function waitTwoFrames(): Promise<void> {
  return new Promise(resolve => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });
}

type ResizeArgs = {width: number; height: number};

function getResizeArgs(callIndex: number): ResizeArgs {
  const calls = mockResizePopover.mock.calls;
  if (callIndex < 0 || callIndex >= calls.length) {
    throw new Error(`Expected a resize call at index ${String(callIndex)}`);
  }
  const [width, height] = calls[callIndex];
  return {width, height};
}

describe('useAutoResize', () => {
  it('calls resize_popover when content renders', async () => {
    await render(<TestComponent contentHeight={200} />);

    await vi.waitFor(() => {
      expect(mockResizePopover).toHaveBeenCalledWith(window.innerWidth, expect.any(Number));
    });
  });

  it('calls resize_popover with the correct height: content + chrome', async () => {
    await render(<TestComponent contentHeight={200} />);

    await vi.waitFor(() => expect(mockResizePopover).toHaveBeenCalledTimes(1));

    // The hook computes: desiredHeight = the content's border-box height + chromeHeight
    // where chromeHeight = window.innerHeight - scrollArea.clientHeight.
    // Verify by measuring the same DOM values the hook reads.
    const content = document.querySelector('[data-testid="content"]');
    const scrollArea = content?.parentElement;
    if (!scrollArea) {
      throw new Error('Test layout: scroll area not found');
    }
    const chromeHeight = Math.max(0, window.innerHeight - scrollArea.clientHeight);

    expect(getResizeArgs(0)).toEqual({
      width: window.innerWidth,
      height: 200 + chromeHeight,
    });
  });

  it('calls resize_popover again when content height changes', async () => {
    const result = await render(<TestComponent contentHeight={200} />);

    await vi.waitFor(() => expect(mockResizePopover).toHaveBeenCalledTimes(1));

    await result.rerender(<TestComponent contentHeight={400} />);

    await vi.waitFor(() => expect(mockResizePopover).toHaveBeenCalledTimes(2));

    // The height delta must match the content height delta exactly.
    // Chrome height is constant between renders, so the difference is purely content.
    expect(getResizeArgs(1).height - getResizeArgs(0).height).toBe(200);
  });

  it('does not call resize_popover when content height is unchanged', async () => {
    const result = await render(<TestComponent contentHeight={200} />);

    await vi.waitFor(() => expect(mockResizePopover).toHaveBeenCalledTimes(1));

    // Re-render with the same height — should NOT trigger a second resize.
    await result.rerender(<TestComponent contentHeight={200} />);

    // The hook uses requestAnimationFrame internally, so waiting two frames
    // guarantees any pending observer→RAF cycle has completed.
    await waitTwoFrames();
    expect(mockResizePopover).toHaveBeenCalledTimes(1);
  });

  it('cleans up ResizeObserver on unmount', async () => {
    const disconnectSpy = vi.fn();
    const OriginalResizeObserver = window.ResizeObserver;
    window.ResizeObserver = class extends OriginalResizeObserver {
      disconnect() {
        disconnectSpy();
        super.disconnect();
      }
    };

    try {
      const result = await render(<TestComponent contentHeight={200} />);
      await result.unmount();
      expect(disconnectSpy).toHaveBeenCalled();
    } finally {
      window.ResizeObserver = OriginalResizeObserver;
    }
  });

  it('logs error when resize_popover IPC fails', async () => {
    const ipcError = new Error('IPC timeout');
    mockResizePopover.mockRejectedValueOnce(ipcError);

    await render(<TestComponent contentHeight={200} />);

    await vi.waitFor(() => expect(mockResizePopover).toHaveBeenCalledTimes(1));
    await vi.waitFor(() => {
      expect(mockReportError).toHaveBeenCalledTimes(1);
      expect(mockReportError).toHaveBeenCalledWith('Failed to resize popover window', ipcError);
      expect(mockReportError.mock.calls[0][1]).toBe(ipcError);
    });
  });
});

// =============================================================================
// Edge cases that require mocked ResizeObserver
// =============================================================================

describe('useAutoResize — no scroll area', () => {
  let capturedCallback: ResizeObserverCallback;
  let savedResizeObserver: typeof ResizeObserver;

  beforeEach(() => {
    savedResizeObserver = window.ResizeObserver;
    window.ResizeObserver = class {
      constructor(cb: ResizeObserverCallback) {
        capturedCallback = cb;
      }
      observe = vi.fn();
      disconnect = vi.fn();
      unobserve = vi.fn();
    };

    vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
      cb(performance.now());
      return 0;
    });
    vi.stubGlobal('cancelAnimationFrame', vi.fn());
  });

  afterEach(() => {
    window.ResizeObserver = savedResizeObserver;
    vi.unstubAllGlobals();
  });

  it('logs error and skips resize when parentElement is null', async () => {
    mockResizePopover.mockClear();

    // A component that attaches the ref to a top-level div (no intermediate scroll area).
    // When the mock ResizeObserver fires the callback with a *detached* element,
    // entry.target.parentElement is null — matching the defensive branch in the hook.
    function NoScrollAreaComponent() {
      const {resizeCallbackRef} = useAutoResize();
      return <div data-testid='probe' ref={resizeCallbackRef} />;
    }

    await render(
      <WithContext>
        <NoScrollAreaComponent />
      </WithContext>,
    );

    // Trigger the captured callback with a detached element (parentElement === null)
    const detached = document.createElement('div');
    const entry = {
      target: detached,
      borderBoxSize: [{blockSize: 200, inlineSize: 400}],
    } as unknown as ResizeObserverEntry;
    capturedCallback([entry], {} as ResizeObserver);

    expect(mockReportError).toHaveBeenCalledTimes(1);
    expect(mockReportError).toHaveBeenCalledWith('No scroll area was found');
    expect(mockResizePopover).not.toHaveBeenCalled();
  });
});
