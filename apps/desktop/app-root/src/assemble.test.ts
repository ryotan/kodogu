import {describe, expect, it, vi} from 'vitest';

import {createElement} from 'react';
import {renderToStaticMarkup} from 'react-dom/server';

import {QueryClient} from '@tanstack/react-query';

import {assemble} from './assemble';

describe('assemble', () => {
  // The error boundary around the router renders this page where no Provider is.
  it('hands out a page for the error boundary around the router that renders outside the router', () => {
    const {AppErrorPage} = assemble({invoke: vi.fn()});

    const page = renderToStaticMarkup(
      createElement(AppErrorPage, {error: new Error('Something broke'), reset: vi.fn()}),
    );

    expect(page).toContain('Something broke');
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
