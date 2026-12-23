import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import {QueryClient} from '@tanstack/react-query';
import {createMemoryHistory} from '@tanstack/react-router';

import {createPackageRouter} from '@kodogu/desktop-routing/router';

import type {Foundation} from '#buildFoundation';
import {buildFoundation} from '#buildFoundation';
import {appConfigFixture} from '#commands/appConfig.fixture';
import type {Invoke} from '#commands/Invoke';

// The foundation as the startup builds it. The router's own checks are in the tests of `@kodogu/desktop-routing`.
// No test here calls the Rust side, but the one that answers `get_config`.
const invoke: Invoke = () => Promise.reject(new Error('the Rust side is not called in these tests'));
const dependencies = {invoke};

describe('the foundation', () => {
  it('hands out the page of the error boundary around the router bound to the foundation', async () => {
    const {AppErrorPage} = buildFoundation(dependencies);

    // Rendered as the entry renders it: outside the router, so outside the Providers of the bound screens.
    const reset = vi.fn();
    const screen = await render(<AppErrorPage error={new Error('Something broke')} reset={reset} />);

    await expect.element(screen.getByText('Something broke')).toBeVisible();
    // Its retry works outside the router as well: it resets the boundary.
    await screen.getByRole('button', {name: 'Try Again'}).click();
    expect(reset).toHaveBeenCalledOnce();
  });

  // The page of a route needs the router around it; outside it, that page would fail while it shows the failure of
  // another.
  it('does not type-check when the page of a route stands in for the page around the router', () => {
    const {RouteErrorPage} = buildFoundation(dependencies);

    // @ts-expect-error -- the page of a route is no page for outside the router
    assertType<Foundation['AppErrorPage']>(RouteErrorPage);
  });

  it('does not type-check when a dependency of the foundation is left out', () => {
    // @ts-expect-error -- the foundation depends on the function that calls the Rust side
    assertType(buildFoundation({}));
  });

  // The root loader fills the cache that the screens read: the settings are read from the Rust side once, and the root
  // layout applies them. A loader or a screen with another client would read them a second time; a screen without the
  // client would not render.
  it('gives the root loader and every screen the query client that the router is created with', async () => {
    const answering = vi.fn((command: string) =>
      command === 'get_config' ? Promise.resolve(appConfigFixture) : Promise.reject(new Error(`No command ${command}`)),
    );
    const built = buildFoundation({invoke: answering as unknown as Invoke});
    const given = new QueryClient({defaultOptions: {queries: {retry: false}}});
    document.documentElement.style.removeProperty('--kodogu-header-height');
    const Router = createPackageRouter({
      defaultErrorComponent: built.RouteErrorPage,
      // A path of no route, so that the root layout renders without a screen below it, which would be loaded lazily.
      history: createMemoryHistory({initialEntries: ['/a-path-of-no-route']}),
      queryClient: given,
      screens: [built.screens],
    });

    await render(<Router />);

    await vi.waitFor(() => {
      expect(document.documentElement.style.getPropertyValue('--kodogu-header-height')).toBe(
        appConfigFixture.popover.layout.headerHeight,
      );
    });
    expect(given.getQueryState(['app-config'])?.dataUpdateCount).toBe(1);
    expect(answering.mock.calls.filter(([command]) => command === 'get_config')).toHaveLength(1);
    expect(
      given
        .getQueryCache()
        .getAll()
        .map(query => query.queryKey),
    ).toStrictEqual([['app-config']]);
  });
});
