import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import type {ReactElement, ReactNode} from 'react';

import {QueryClient, useQueryClient} from '@tanstack/react-query';
import {createMemoryHistory, Outlet, RouterProvider} from '@tanstack/react-router';

import type {FoundationRouteId, RouteId, ScreenMap} from './router.ts';
import {BoundScreens, createAppRouter} from './router.ts';

// The screens that the tests bind: each renders only its child. The route tree of the tests has the example's route
// (`kodogu-example-routes`), as a tool's route.
const example = '/(tools)/example/';
const foundationMap = {
  __root__: {component: Outlet},
  '/_app': {component: Outlet},
  '/_app/': {component: Outlet},
  '/popover': {component: Outlet},
} satisfies ScreenMap<FoundationRouteId>;
const everyRouteMap = {...foundationMap, [example]: {component: Outlet}} satisfies ScreenMap<RouteId>;

function Pass({children}: {children?: ReactNode}): ReactElement {
  return <>{children}</>;
}

// Bound screens as `bindScreens` of `@kodogu/desktop-injection` makes them, with a Provider that renders its child.
function bind<TId extends RouteId>(screens: ScreenMap<TId>): BoundScreens<TId> {
  return new BoundScreens(screens, Pass);
}

type Full = BoundScreens<RouteId>;
const full: Full = bind(everyRouteMap);
const fullAgain: Full = bind(everyRouteMap);
const foundation = bind(foundationMap);
const exampleOnly = bind({[example]: {component: Outlet}});
const partial = bind({'/popover': {component: Outlet}});
type Partial = typeof partial;
const none = bind({});
type None = typeof none;

const context = {loadBeforeFirstScreen: () => Promise.resolve()};
const defaultErrorComponent = ({error}: {error: unknown}) => <p>{String(error)}</p>;
const options = {queryClient: new QueryClient(), context, defaultErrorComponent};

// A value whose type is a union, as a startup that chooses its screens by a condition would have.
function either<A, B>(first: A, _second: B): A | B {
  return first;
}

describe('the router', () => {
  it('shows the screen that the bound screens have for a route', () => {
    function Popover(): ReactElement {
      return <p>popover</p>;
    }
    const router = createAppRouter({...options, screens: [bind({...everyRouteMap, '/popover': {component: Popover}})]});

    expect(router.routesById['/popover'].options.component).toBe(Popover);
  });

  // Core-5 and Core-13: bound screens are only an instance of `BoundScreens`, for the routes it was made with. A value
  // written by hand fails the type check as well, and the lint (`no-unsafe-class-instance-assignment`).
  it('does not type-check bound screens of fewer routes as those of more', () => {
    // @ts-expect-error -- `partial` has a screen for `/popover` only
    assertType<Full>(partial);
    const view: object = partial;
    // @ts-expect-error -- nor through a view without its members
    assertType<Full>(view);
  });

  it('does not type-check when the router context lacks what the root loader runs', () => {
    // @ts-expect-error -- `loadBeforeFirstScreen` is missing
    assertType(createAppRouter({...options, context: {}, screens: [full]}));
  });

  it('does not type-check when the router is created without the query client', () => {
    // @ts-expect-error -- `queryClient` is missing
    assertType(createAppRouter({context, defaultErrorComponent, screens: [full]}));
  });

  // The router's context has no client: what renders the router cannot give the loader another one than the screens'.
  it('does not type-check when a client is given to the router as it renders', () => {
    const router = createAppRouter({...options, screens: [full]});

    assertType(
      <RouterProvider
        // @ts-expect-error -- the router's context holds the loader bound to the client, and no client
        context={{queryClient: new QueryClient()}}
        router={router}
      />,
    );
  });

  it('gives the root loader and the screens the query client that it is created with', async () => {
    const given = new QueryClient();
    const load = vi.fn((_queryClient: QueryClient) => Promise.resolve());
    const read: QueryClient[] = [];
    function Root(): ReactElement {
      read.push(useQueryClient());
      return <p>root</p>;
    }
    const router = createAppRouter({
      ...options,
      queryClient: given,
      context: {loadBeforeFirstScreen: load},
      screens: [bind({...everyRouteMap, __root__: {component: Root}})],
    });
    router.update({...router.options, history: createMemoryHistory({initialEntries: ['/popover']})});

    const screen = await render(<RouterProvider router={router} />);

    await expect.element(screen.getByText('root')).toBeVisible();
    // By identity: two new clients are equal by their contents.
    expect(load.mock.calls.map(([client]) => client === given)).toStrictEqual([true]);
    expect(read.length).toBeGreaterThan(0);
    expect(read.every(client => client === given)).toBe(true);
  });
});

// The type check of the router's screens: each row is what the list holds, each test one form of the list.
describe('the router with every package once', () => {
  it('type-checks as a tuple written in place', () => {
    assertType(createAppRouter({...options, screens: [full]}));
  });

  it('type-checks as a readonly tuple', () => {
    const screens = [full] as const;
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check as an array of unknown length', () => {
    const screens: Full[] = [full];
    // @ts-expect-error -- the array could hold no package or one twice
    assertType(createAppRouter({...options, screens}));
  });

  it('type-checks as a union of complete tuples', () => {
    const screens = either<[Full], readonly [Full]>([full], [full] as const);
    assertType(createAppRouter({...options, screens}));
  });

  // M-2: an element whose type is a union of two different bound screens, each with the tool's route.
  it('type-checks with a union in an element whose variants each have the routes that the others lack', () => {
    const element = either<typeof exampleOnly, Full>(exampleOnly, full);
    assertType(createAppRouter({...options, screens: [foundation, element]}));
  });
});

describe('the router with a package missing', () => {
  it('does not type-check as a tuple written in place', () => {
    // @ts-expect-error -- no route has a screen
    assertType(createAppRouter({...options, screens: []}));
  });

  it('does not type-check as a readonly tuple', () => {
    const screens = [] as const;
    // @ts-expect-error -- no route has a screen
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check as an array of unknown length', () => {
    const screens: BoundScreens<RouteId>[] = [];
    // @ts-expect-error -- the array could hold no package
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check as a union of tuples, one of them without the package', () => {
    const screens = either<[Full], []>([full], []);
    // @ts-expect-error -- one member of the union has no screen
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check with a union in an element, one variant without the package', () => {
    const element = either<Full, None>(full, none);
    // @ts-expect-error -- one variant of the element has no screen
    assertType(createAppRouter({...options, screens: [element]}));
  });

  it("does not type-check without the tool's screens", () => {
    // @ts-expect-error -- the tool's route has no screen
    assertType(createAppRouter({...options, screens: [foundation]}));
  });

  it("does not type-check with a union in an element, one variant without the tool's route", () => {
    const element = either<typeof exampleOnly, typeof foundation>(exampleOnly, foundation);
    // @ts-expect-error -- one variant of the element has no screen for the tool's route
    assertType(createAppRouter({...options, screens: [foundation, element]}));
  });
});

// R-18: a route with two screens is found when the router is created, before the first screen.
describe('the router with a package twice', () => {
  it('stops a build for development', () => {
    expect(() => createAppRouter({...options, screens: [full, fullAgain]})).toThrow(
      'The route __root__ has a screen in two packages',
    );
  });

  it('keeps the first screen and warns in a release build', () => {
    function First(): ReactElement {
      return <p>first</p>;
    }
    vi.stubEnv('DEV', false);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      const router = createAppRouter({
        ...options,
        screens: [bind({...everyRouteMap, '/popover': {component: First}}), partial],
      });

      expect(router.routesById['/popover'].options.component).toBe(First);
      expect(warn).toHaveBeenCalledExactlyOnceWith(
        'The route /popover has a screen in two packages; the first one is shown',
      );
    } finally {
      warn.mockRestore();
      vi.unstubAllEnvs();
    }
  });
});

describe('the router with a route missing', () => {
  it('does not type-check as a tuple written in place', () => {
    // @ts-expect-error -- every route but `/popover` has no screen
    assertType(createAppRouter({...options, screens: [partial]}));
  });

  it('does not type-check as a readonly tuple', () => {
    const screens = [partial] as const;
    // @ts-expect-error -- every route but `/popover` has no screen
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check as an array of unknown length', () => {
    const screens = [partial];
    // @ts-expect-error -- the array could hold no package, and its package has one route only
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check as a union of tuples, one of them with a route missing', () => {
    const screens = either<[Full], [Partial]>([full], [partial]);
    // @ts-expect-error -- one member of the union has no screen for the other routes
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check with a union in an element, one variant without every route', () => {
    const element = either<Full, Partial>(full, partial);
    // @ts-expect-error -- one variant of the element has no screen for the other routes
    assertType(createAppRouter({...options, screens: [element]}));
  });
});
