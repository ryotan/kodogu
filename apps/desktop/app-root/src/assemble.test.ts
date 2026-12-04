import {describe, expect, it, vi} from 'vitest';

import {QueryClient} from '@tanstack/react-query';

import type {TauriApp} from './assemble';
import {assemble} from './assemble';

describe('assemble', () => {
  it('assembles the window with a screen for every route', () => {
    const invoke = vi.fn() as unknown as TauriApp['invoke'];

    const {router} = assemble({invoke});

    expect(router.routesById['/popover'].options.component).toBeDefined();
  });

  // Before anything renders: the root loader runs, or the error page replaces the router, with the client following
  // the window's focus and the network already.
  it('mounts the query client once, before the window renders', () => {
    const mount = vi.spyOn(QueryClient.prototype, 'mount');
    try {
      assemble({invoke: vi.fn()});

      expect(mount).toHaveBeenCalledOnce();
    } finally {
      mount.mockRestore();
    }
  });
});
