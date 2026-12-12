import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import {QueryClient} from '@tanstack/react-query';
import {createMemoryHistory, Outlet, RouterProvider} from '@tanstack/react-router';

import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';
import {definePackageContext} from '@kodogu/desktop-injection/definePackageContext';
import type {FoundationScreens} from '@kodogu/desktop-routing/router';
import {createAppRouter} from '@kodogu/desktop-routing/router';

import {buildExample} from '#buildExample';

// The router needs a screen for each of the foundation's routes. The test gives each one that renders only its child,
// so that what the test sees is the example's screen.
const foundationScreenMap = {
  __root__: {component: Outlet},
  '/_app': {component: Outlet},
  '/_app/': {component: Outlet},
  '/popover': {component: Outlet},
} satisfies FoundationScreens;
const foundationScreens = definePackageContext<undefined>('the foundation as the test gives it').bindScreens(
  undefined,
  foundationScreenMap,
);

// Answers the example's command as the Rust side would, with a greeting that only this function gives.
const invoke = vi.fn((command: string, args?: {name?: string}) =>
  command === 'greet_with_the_example'
    ? Promise.resolve(`echo ${args?.name ?? ''}`)
    : Promise.reject(new Error(`No command ${command}`)),
);

describe('the example', () => {
  it('renders its screen with what its command answers through the given invoke', async () => {
    const example = buildExample({invoke: invoke as unknown as Invoke});
    const router = createAppRouter({
      queryClient: new QueryClient(),
      context: {loadBeforeFirstScreen: () => Promise.resolve()},
      defaultErrorComponent: ({error}) => <p>{String(error)}</p>,
      screens: [foundationScreens, example.screens],
    });
    router.update({...router.options, history: createMemoryHistory({initialEntries: ['/example']})});

    const screen = await render(<RouterProvider router={router} />);

    await expect.element(screen.getByText('echo KoDoGu')).toBeVisible();
    expect(invoke).toHaveBeenCalledExactlyOnceWith('greet_with_the_example', {name: 'KoDoGu'});
  });

  it('stops the start for a route whose screen another package has as well, beyond what its type shows', () => {
    const example = buildExample({invoke: invoke as unknown as Invoke});
    const withTheExamplesRoute = {...foundationScreenMap, '/(tools)/example/': {component: Outlet}};
    const narrowed: FoundationScreens = withTheExamplesRoute;
    const foundation = definePackageContext<undefined>('a foundation with an extra screen').bindScreens(
      undefined,
      narrowed,
    );

    expect(() =>
      createAppRouter({
        queryClient: new QueryClient(),
        context: {loadBeforeFirstScreen: () => Promise.resolve()},
        defaultErrorComponent: ({error}) => <p>{String(error)}</p>,
        screens: [example.screens, foundation],
      }),
    ).toThrow('The route /(tools)/example/ has a screen in two packages');
  });

  // R-18 in a release build: the screen that the router keeps reads what the same package was built with.
  it('shows the first package with its own dependencies when a release build has it twice', async () => {
    const answering = (greeting: string) =>
      vi.fn((_command: string, args?: {name?: string}) =>
        Promise.resolve(`${greeting} ${args?.name ?? ''}`),
      ) as unknown as Invoke;
    const first = buildExample({invoke: answering('first')});
    const second = buildExample({invoke: answering('second')});
    vi.stubEnv('DEV', false);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      const router = createAppRouter({
        queryClient: new QueryClient(),
        context: {loadBeforeFirstScreen: () => Promise.resolve()},
        defaultErrorComponent: ({error}) => <p>{String(error)}</p>,
        screens: [foundationScreens, first.screens, second.screens],
      });
      router.update({...router.options, history: createMemoryHistory({initialEntries: ['/example']})});

      const screen = await render(<RouterProvider router={router} />);

      await expect.element(screen.getByText('first KoDoGu')).toBeVisible();
      expect(warn).toHaveBeenCalledExactlyOnceWith(
        'The route /(tools)/example/ has a screen in two packages; the first one is shown',
      );
    } finally {
      warn.mockRestore();
      vi.unstubAllEnvs();
    }
  });

  // Core-5: what `buildExample` returns does not give the example's screens to bind with another package's context.
  it('hands out its screens bound, without a map to bind to another context or a Provider to replace', () => {
    const example = buildExample({invoke: invoke as unknown as Invoke});

    // @ts-expect-error -- bound screens have no member with their map
    assertType(example.screens.screens);
    // @ts-expect-error -- nor a Provider that a writable view could replace
    assertType<{Provider: unknown}>(example.screens);
    expect(Object.keys(example.screens)).toStrictEqual([]);
  });

  it('is in no router that is created without its screens', () => {
    const options = {
      queryClient: new QueryClient(),
      context: {loadBeforeFirstScreen: () => Promise.resolve()},
      defaultErrorComponent: ({error}: {error: unknown}) => <p>{String(error)}</p>,
    };
    // @ts-expect-error -- the example's route has no screen
    assertType(createAppRouter({...options, screens: [foundationScreens]}));
  });
});
