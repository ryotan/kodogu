import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import {QueryClient} from '@tanstack/react-query';
import {createMemoryHistory} from '@tanstack/react-router';

import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';
import {createPackageRouter} from '@kodogu/desktop-routing/router';

import {buildExample} from '#buildExample';
import {GreetingPage} from '#screens/GreetingPage';

vi.mock('#screens/GreetingPage', {spy: true});

// Answers the example's command as the Rust side would, with a greeting that only this function gives.
const invoke = vi.fn((command: string, args?: {name?: string}) =>
  command === 'greet_with_the_example'
    ? Promise.resolve(`echo ${args?.name ?? ''}`)
    : Promise.reject(new Error(`No command ${command}`)),
);

describe('the example', () => {
  it('renders its screen with what its command answers through the given invoke', async () => {
    const example = buildExample({invoke: invoke as unknown as Invoke});
    const Router = createPackageRouter({
      history: createMemoryHistory({initialEntries: ['/example']}),
      queryClient: new QueryClient(),
      defaultErrorComponent: ({error}) => <p>{String(error)}</p>,
      screens: [example.screens],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('echo KoDoGu')).toBeVisible();
    expect(invoke).toHaveBeenCalledExactlyOnceWith('greet_with_the_example', {name: 'KoDoGu'});
    // The loader called it, before the screen rendered: without the loader the screen would call it and show the same.
    expect(invoke).toHaveBeenCalledBefore(vi.mocked(GreetingPage));
  });

  // In a release build, the screen that the router keeps reads what the same package was built with.
  it('shows the first package with its own dependencies when a release build has it twice', async () => {
    const answering = (greeting: string) =>
      vi.fn((_command: string, args?: {name?: string}) => Promise.resolve(`${greeting} ${args?.name ?? ''}`));
    const ofFirst = answering('first');
    const ofSecond = answering('second');
    const first = buildExample({invoke: ofFirst as unknown as Invoke});
    const second = buildExample({invoke: ofSecond as unknown as Invoke});
    const queryClient = new QueryClient();
    vi.stubEnv('DEV', false);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      const Router = createPackageRouter({
        history: createMemoryHistory({initialEntries: ['/example']}),
        queryClient,
        defaultErrorComponent: ({error}) => <p>{String(error)}</p>,
        screens: [first.screens, second.screens],
      });

      const screen = await render(<Router />);

      await expect.element(screen.getByText('first KoDoGu')).toBeVisible();
      expect(ofFirst).toHaveBeenCalledOnce();
      // The loader filled the cache before the screen read it. Now the screen itself calls the command that it has.
      await queryClient.invalidateQueries();
      expect(ofFirst).toHaveBeenCalledTimes(2);
      expect(ofSecond).not.toHaveBeenCalled();
      expect(warn).toHaveBeenCalledExactlyOnceWith(
        'The route /(tools)/example/ has two screens; only the first is shown',
      );
    } finally {
      warn.mockRestore();
      vi.unstubAllEnvs();
    }
  });

  // What `buildExample` returns does not give the example's screens to bind with another package's context.
  it('hands out its screens bound, without a map to bind to another context or a Provider to replace', () => {
    const example = buildExample({invoke: invoke as unknown as Invoke});

    // @ts-expect-error -- bound screens have no member with their map
    assertType(example.screens.screens);
    // @ts-expect-error -- nor a Provider that a writable view could replace
    assertType<{Provider: unknown}>(example.screens);
    expect(Object.keys(example.screens)).toStrictEqual([]);
  });
});
