import {describe, expect, it} from 'vitest';
import {render} from 'vitest-browser-react';

import type {ReactElement} from 'react';

import {BoundScreens} from '@kodogu/desktop-routing/router';

import {definePackageContext} from './definePackageContext';

// A package written as a tool would write it: a clock, which every package may use, and a command of its own.
type Clock = {now: () => Date};
type GreetingContext = {
  clock: Clock;
  greet: (name: string) => Promise<string>;
};
const {usePackageContext, bindScreens, bindComponent, ContextProvider} =
  definePackageContext<GreetingContext>('the greeting tool');

function Stamp(): ReactElement {
  const {clock} = usePackageContext();
  return <p>{clock.now().toISOString()}</p>;
}

describe('definePackageContext', () => {
  // What the router renders inside the bound screens' Provider is tested where a package's screens are rendered through
  // the router (`buildExample.spec.tsx`): the Provider is no member that a test could render alone.
  it('binds the screens into a value that only the router reads', () => {
    const context: GreetingContext = {
      clock: {now: () => new Date('2026-11-28T09:00:00Z')},
      greet: name => Promise.resolve(`Hello, ${name}`),
    };

    const bound = bindScreens(context, {});

    expect(bound).toBeInstanceOf(BoundScreens);
    expect(Object.keys(bound)).toStrictEqual([]);
  });

  it('provides the context to a bound component rendered outside any Provider', async () => {
    const context: GreetingContext = {
      clock: {now: () => new Date('2026-11-28T10:00:00Z')},
      greet: name => Promise.resolve(`Hello, ${name}`),
    };
    const BoundStamp = bindComponent(context, Stamp);

    const screen = await render(<BoundStamp />);

    await expect.element(screen.getByText('2026-11-28T10:00:00.000Z')).toBeVisible();
  });

  it('provides a context that a test or a story builds to what is rendered inside', async () => {
    const context: GreetingContext = {
      clock: {now: () => new Date('2026-11-28T11:00:00Z')},
      greet: name => Promise.resolve(`Hello, ${name}`),
    };

    const screen = await render(
      <ContextProvider context={context}>
        <Stamp />
      </ContextProvider>,
    );

    await expect.element(screen.getByText('2026-11-28T11:00:00.000Z')).toBeVisible();
  });

  it('names the package when its context was not provided', async () => {
    await expect(render(<Stamp />)).rejects.toThrow('The context of the greeting tool was not provided');
  });
});
