import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import {QueryClient} from '@tanstack/react-query';
import {createMemoryHistory, RouterProvider} from '@tanstack/react-router';

import {createAppRouter} from '@kodogu/desktop-routing/router';

import {buildFoundation} from '#buildFoundation';
import {appConfigFixture} from '#commands/appConfig.fixture';
import type {Invoke} from '#commands/Invoke';
import {PopoverRouteErrorPage} from '#components/PopoverRouteErrorPage';
import {foundationScreenMap} from '#screens';

// The foundation as the startup builds it. The router's own checks are in the tests of `@kodogu/desktop-routing`.
// No test here calls the Rust side, but the one that answers `get_config`.
const invoke: Invoke = () => Promise.reject(new Error('the Rust side is not called in these tests'));
const dependencies = {invoke};
const options = {
  queryClient: new QueryClient(),
  context: {loadBeforeFirstScreen: () => Promise.resolve()},
  defaultErrorComponent: PopoverRouteErrorPage,
};

describe('the foundation', () => {
  it('puts its screens into the router', () => {
    const router = createAppRouter({...options, screens: [buildFoundation(dependencies).screens]});

    expect(router.routesById['/popover'].options.component).toBe(foundationScreenMap['/popover'].component);
  });

  it('hands out the page of the error boundary around the router bound to the foundation', async () => {
    const {AppErrorPage} = buildFoundation(dependencies);

    // Rendered as the entry renders it: outside the router, so outside the Providers of the bound screens.
    const screen = await render(<AppErrorPage error={new Error('Something broke')} reset={vi.fn()} />);

    await expect.element(screen.getByText('Something broke')).toBeVisible();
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
    const router = createAppRouter({
      ...options,
      queryClient: given,
      context: {loadBeforeFirstScreen: built.loadBeforeFirstScreen},
      screens: [built.screens],
    });
    // A path of no route, so that the root layout renders without a screen below it, which would be loaded lazily.
    router.update({...router.options, history: createMemoryHistory({initialEntries: ['/a-path-of-no-route']})});

    await render(<RouterProvider router={router} />);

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
