import {assertType, describe, expect, it, vi} from 'vitest';
import {render} from 'vitest-browser-react';

import type {ReactElement, ReactNode} from 'react';
import {createContext} from 'react';

import {QueryClient, useQueryClient} from '@tanstack/react-query';
import type {AnyRoute, LoaderFnContext, Register} from '@tanstack/react-router';
import {createMemoryHistory, createRouter, Outlet} from '@tanstack/react-router';

import {routeTree} from '#route-tree';

import type {RouterContext} from './routeLoads.ts';
import {createRouterContext, loadOf} from './routeLoads.ts';
import type {AppRouter, CertainIdsOf, FoundationRouteId, RouteEntry, RouteErrorPage, RouteId} from './router.ts';
import {BoundScreens, boundRouteErrorPage, createAppRouter, createPackageRouter} from './router.ts';

// The screens that the tests bind: each renders only its child. The route tree of the tests has the example's route
// (`kodogu-example-routes`), as a tool's route. The routes are read from the tree, so that a tool that is added changes
// no test here.
type ToolRouteId = Exclude<RouteId, FoundationRouteId>;
const everyRouteId = Object.keys(createRouter({routeTree, context: createRouterContext({})}).routesById) as RouteId[];
const isToolRouteId = (id: RouteId): id is ToolRouteId => id.startsWith('/(tools)/');
const isFoundationRouteId = (id: RouteId): id is FoundationRouteId => !isToolRouteId(id);

// What a loader runs, doing nothing.
const idle = () => Promise.resolve();

// Entries whose screens render only their child. `everyRoute` is typed as one that certainly has every route.
function outlets(ids: readonly RouteId[]): RouteEntry[] {
  return ids.map(id => ({id, component: Outlet, load: idle}) as RouteEntry);
}
const everyRoute = outlets(everyRouteId);
const everyRouteBut = (id: RouteId) => outlets(everyRouteId.filter(other => other !== id));

function Pass({children}: {children?: ReactNode}): ReactElement {
  return <>{children}</>;
}

// Bound screens as `bindScreens` of `@kodogu/desktop-injection` makes them, with a Provider that renders its child.
function bind<const TEntries extends readonly RouteEntry[]>(
  ...entries: TEntries
): BoundScreens<CertainIdsOf<TEntries>> {
  return BoundScreens.of(entries, Pass);
}
function bindIn<const TEntries extends readonly RouteEntry[]>(
  Provider: typeof Pass,
  ...entries: TEntries
): BoundScreens<CertainIdsOf<TEntries>> {
  return BoundScreens.of(entries, Provider);
}

type Full = BoundScreens<RouteId>;
// Bound screens of routes that are read from the tree, which the type cannot count.
function certainly<TId extends RouteId>(entries: readonly RouteEntry[], Provider = Pass): BoundScreens<TId> {
  return BoundScreens.of(entries, Provider) as BoundScreens<TId>;
}
const full: Full = certainly(everyRoute);
const fullAgain: Full = certainly(everyRoute);
const foundation = certainly<FoundationRouteId>(outlets(everyRouteId.filter(isFoundationRouteId)));
const toolsOnly = certainly<ToolRouteId>(outlets(everyRouteId.filter(isToolRouteId)));
const partial = bind({id: '/popover', component: Outlet});
type OneRoute = typeof partial;
const none = bind();
type None = typeof none;

const defaultErrorComponent = ({error}: {error: unknown}) => <p>{String(error)}</p>;
const options = {
  queryClient: new QueryClient(),
  defaultErrorComponent: boundRouteErrorPage(defaultErrorComponent, Pass),
};

// A value whose type is a union, as a startup that chooses its screens by a condition would have.
function either<A, B>(first: A, _second: B): A | B {
  return first;
}

// The address of the popover's screen, in memory.
function atPopover() {
  return createMemoryHistory({initialEntries: ['/popover']});
}

describe('the router', () => {
  it('shows the screen that the bound screens have for a route', async () => {
    function Popover(): ReactElement {
      return <p>popover</p>;
    }
    const Router = createAppRouter({
      ...options,
      history: atPopover(),
      screens: [certainly<RouteId>([{id: '/popover', component: Popover}, ...everyRouteBut('/popover')])],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('popover')).toBeVisible();
  });

  // Bound screens are only an instance of `BoundScreens`, for the routes it was made with. A value
  // written by hand fails the type check as well, and the lint (`no-unsafe-class-instance-assignment`).
  it('does not type-check bound screens of fewer routes as those of more', () => {
    // @ts-expect-error -- `partial` has a screen for `/popover` only
    assertType<Full>(partial);
    const view: object = partial;
    // @ts-expect-error -- nor through a view without its members
    assertType<Full>(view);
  });

  it('does not type-check when screens are bound without what the loader of their route runs', () => {
    // @ts-expect-error -- the root route has a loader, and nothing is given for it
    assertType(bind({id: '__root__', component: Outlet}));
    // @ts-expect-error -- the route of the popover has none, and something is given for it
    assertType(bind({id: '/popover', component: Outlet, load: idle}));
    // @ts-expect-error -- no route has this ID
    assertType(bind({id: '/popovr', component: Outlet}));
    assertType(bind({id: '/popover', component: Outlet}));
  });

  it('does not count a route that the bound screens may lack', () => {
    const popover = {id: '/popover', component: Outlet} as const;
    const app = {id: '/_app', component: Outlet} as const;
    assertType<BoundScreens<'/_app' | '/popover'>>(bind(popover, app));
    const listed: RouteEntry<'/popover'>[] = [popover];
    // @ts-expect-error -- the array could be empty
    assertType<BoundScreens<'/popover'>>(bind(...listed));
    // @ts-expect-error -- the entry is for one of the two routes
    assertType<BoundScreens<'/popover'>>(bind(either<typeof popover, typeof app>(popover, app)));
    // @ts-expect-error -- one of the two lists has no entry
    assertType<BoundScreens<'/popover'>>(bind(...either<[typeof popover], []>([popover], [])));
  });

  it('runs what the package gives for a loader when it is a method of a class', async () => {
    class Root {
      readonly id = '__root__';
      readonly clients: QueryClient[] = [];
      readonly component = () => <p>root</p>;
      load(queryClient: QueryClient): Promise<void> {
        this.clients.push(queryClient);
        return Promise.resolve();
      }
    }
    const root = new Root();
    const Router = createPackageRouter({
      ...options,
      history: atPopover(),
      screens: [bind(root)],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('root')).toBeVisible();
    expect(root.clients.map(client => client === options.queryClient)).toStrictEqual([true]);
  });

  it('does not type-check when the router is created without the query client', () => {
    // @ts-expect-error -- `queryClient` is missing
    assertType(createAppRouter({defaultErrorComponent: options.defaultErrorComponent, screens: [full]}));
  });

  // What the router was created with is all that it renders with: TanStack's own `RouterProvider` would take a `Wrap` in
  // place of the packages' Providers, or a context in place of the loader.
  it('does not type-check when what renders the router gives it anything', () => {
    const Router: AppRouter = createAppRouter({...options, screens: [full]});

    // @ts-expect-error -- the router takes no wrapper
    assertType(<Router Wrap={Pass} />);
    // @ts-expect-error -- nor a context
    assertType(<Router context={createRouterContext({})} />);
  });

  it('renders with what it was created with when the options change later', async () => {
    function Provider({children}: {children?: ReactNode}): ReactElement {
      return <section aria-label="the package's Provider">{children}</section>;
    }
    const given = vi.fn(() => Promise.resolve());
    const later = vi.fn(() => Promise.resolve());
    const root = {id: '__root__' as const, component: Outlet, load: given};
    const screens: [Full] = [certainly([root, ...everyRouteBut('__root__')], Provider)];
    const Router = createAppRouter({...options, history: atPopover(), screens});
    screens.pop();
    root.load = later;

    const screen = await render(<Router />);

    await expect.element(screen.getByRole('region', {name: "the package's Provider"}).first()).toBeInTheDocument();
    expect([given.mock.calls.length, later.mock.calls.length]).toStrictEqual([1, 0]);
  });

  it('gives the root loader and the screens the query client that it is created with', async () => {
    const given = new QueryClient();
    const load = vi.fn((_queryClient: QueryClient) => Promise.resolve());
    const read: QueryClient[] = [];
    function Root(): ReactElement {
      read.push(useQueryClient());
      return <p>root</p>;
    }
    const Router = createAppRouter({
      ...options,
      history: atPopover(),
      queryClient: given,
      screens: [certainly<RouteId>([{id: '__root__', component: Root, load}, ...everyRouteBut('__root__')])],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('root')).toBeVisible();
    // By identity: two new clients are equal by their contents.
    expect(load.mock.calls.map(([client]) => client === given)).toStrictEqual([true]);
    expect(read.length).toBeGreaterThan(0);
    expect(read.every(client => client === given)).toBe(true);
  });
});

describe('what a loader runs', () => {
  type ArgumentOf<TId extends string> = LoaderFnContext<Register, AnyRoute, TId, object, object, RouterContext>;

  it('has the type that the route of the loader declares', () => {
    assertType((argument: ArgumentOf<'__root__'>): Promise<unknown> => loadOf(argument)());
    // @ts-expect-error -- the function of the root route takes nothing but the client that it is bound to
    assertType((argument: ArgumentOf<'__root__'>) => loadOf(argument)('a name'));
    // @ts-expect-error -- the route of the popover declares no function
    assertType((argument: ArgumentOf<'/popover'>) => loadOf(argument));
  });

  it('does not type-check in a context with a function that no route declares so', () => {
    assertType(createRouterContext({}));
    // @ts-expect-error -- the function of the root route is called without an argument
    assertType(createRouterContext({__root__: (name: string) => Promise.resolve(name)}));
    // @ts-expect-error -- no route has this ID
    assertType(createRouterContext({__roo__: () => Promise.resolve()}));
  });
});

describe('the screens of a route', () => {
  const Context = createContext('no context');
  const providing = (value: string) => {
    function Provider({children}: {children?: ReactNode}): ReactElement {
      return <Context value={value}>{children}</Context>;
    }
    return Provider;
  };
  function Reads({children}: {children?: ReactNode}): ReactElement {
    return (
      <div>
        <Context.Consumer>{value => value}</Context.Consumer>
        {children}
      </div>
    );
  }
  function Root(): ReactElement {
    return (
      <Reads>
        <Outlet />
      </Reads>
    );
  }
  const root = {id: '__root__', component: Root, load: idle} as const;
  const popover = {id: '/popover', component: () => <Reads />} as const;

  // One package can bind its screens in two calls, each with a context of its own.
  it('read the context that they were bound with, whatever the order of the list', async () => {
    const ofRoot = bindIn(providing('of the root,'), root);
    const ofPopover = bindIn(providing('of the popover'), popover);

    for (const screens of [
      [ofRoot, ofPopover],
      [ofPopover, ofRoot],
    ]) {
      const Router = createPackageRouter({...options, history: atPopover(), screens});
      const screen = await render(<Router />);
      await expect.element(screen.getByText('of the root,of the popover')).toBeVisible();
      await screen.unmount();
    }
  });

  // TanStack Router waits for `preload` and then removes it, by which it knows that the component is loaded.
  it('are loaded by the router before they are shown when they are lazy ones', async () => {
    const order: string[] = [];
    function Lazy(): ReactElement {
      order.push('shown');
      return <p>lazy</p>;
    }
    const lazy: typeof Lazy & {preload?: () => Promise<void>} = Object.assign(Lazy, {
      preload: async () => {
        await new Promise(resolve => setTimeout(resolve, 50));
        order.push('loaded');
        delete lazy.preload;
      },
    });
    const Router = createPackageRouter({
      ...options,
      history: atPopover(),
      screens: [bind({id: '/popover', component: lazy})],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('lazy')).toBeVisible();
    expect(order.slice(0, 2)).toStrictEqual(['loaded', 'shown']);
  });

  it('have the `preload` of a lazy one as long as it has it, called on it', async () => {
    const lazy: {(): ReactElement; preload?: () => Promise<void>; ready?: boolean} = Object.assign(() => <p>lazy</p>, {
      async preload(this: {preload?: unknown; ready?: boolean}): Promise<void> {
        this.ready = true;
        delete this.preload;
        await Promise.resolve();
      },
    });
    const bound: {preload?: () => Promise<void> | undefined} = boundRouteErrorPage(lazy, Pass);

    await bound.preload?.();

    expect(lazy.ready).toBe(true);
    expect(bound.preload).toBeUndefined();
  });

  it('stay those of the routes that they were bound for when the entries change later', async () => {
    const shown: RouteEntry = {id: '/popover', component: () => <p>popover</p>};
    const other: RouteEntry = {id: '/_app', component: () => <p>app</p>};
    const screens = [bind(shown, other)];
    Object.assign(shown, {id: '/_app'});
    Object.assign(other, {id: '/popover'});
    const Router = createPackageRouter({...options, history: atPopover(), screens});

    const screen = await render(<Router />);

    await expect.element(screen.getByText('popover')).toBeVisible();
  });

  it('does not type-check when the page of a failed route is not bound', () => {
    // @ts-expect-error -- the page would be shown outside the Provider of its package
    assertType<RouteErrorPage>(defaultErrorComponent);
  });
});

describe("the router of a package's test", () => {
  it("shows the package's screen without a screen for the other routes", async () => {
    function Popover(): ReactElement {
      return <p>popover</p>;
    }
    const Router = createPackageRouter({
      queryClient: new QueryClient(),
      defaultErrorComponent,
      history: atPopover(),
      screens: [bind({id: '/popover', component: Popover})],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('popover')).toBeVisible();
  });

  // The loader of a defined route is tested alone as well, in a router of TanStack's own.
  it('leaves the loader of a route without a screen in place, with nothing to load', async () => {
    const defined: AnyRoute = createRouter({routeTree, context: createRouterContext({})}).routesById.__root__;
    const {loader} = defined.options as {loader: unknown};
    const Router = createPackageRouter({
      ...options,
      history: atPopover(),
      screens: [bind({id: '/popover', component: () => <p>popover</p>})],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('popover')).toBeVisible();
    expect((defined.options as {loader: unknown}).loader).toBe(loader);
  });

  // The route objects are the module's: the screens of one test must not appear in the next.
  it('shows none of the screens that an earlier router gave a route', async () => {
    const earlier = () => <p>earlier</p>;
    createPackageRouter({
      ...options,
      screens: [
        bind({
          id: '__root__',
          component: earlier,
          load: idle,
          pendingComponent: earlier,
          errorComponent: earlier,
          notFoundComponent: earlier,
        }),
      ],
    });
    const Router = createPackageRouter({
      ...options,
      history: atPopover(),
      screens: [bind({id: '__root__', component: Outlet, load: () => Promise.reject(new Error('The load failed'))})],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('Error: The load failed')).toBeVisible();
    expect(screen.getByText('earlier').query()).toBeNull();
  });

  it('does not type-check as the router of a window', () => {
    const Router = createPackageRouter({queryClient: new QueryClient(), defaultErrorComponent, screens: [partial]});

    // @ts-expect-error -- it can lack a screen for a route
    assertType<AppRouter>(Router);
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

  // An element whose type is a union of two different bound screens, each with the tool's route.
  it('type-checks with a union in an element whose variants each have the routes that the others lack', () => {
    const element = either<typeof toolsOnly, Full>(toolsOnly, full);
    assertType(createAppRouter({...options, screens: [foundation, element]}));
  });
});

describe('the router with a package missing', () => {
  it('does not type-check as a tuple written in place', () => {
    // @ts-expect-error -- no route has a screen
    expect(() => createAppRouter({...options, screens: []})).toThrow('has no screen');
  });

  it('does not type-check as a readonly tuple', () => {
    const screens = [] as const;
    // @ts-expect-error -- no route has a screen
    expect(() => createAppRouter({...options, screens})).toThrow('has no screen');
  });

  it('does not type-check as an array of unknown length', () => {
    const screens: BoundScreens<RouteId>[] = [];
    // @ts-expect-error -- the array could hold no package
    expect(() => createAppRouter({...options, screens})).toThrow('has no screen');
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
    expect(() => createAppRouter({...options, screens: [foundation]})).toThrow('has no screen');
  });

  it("does not type-check with a union in an element, one variant without the tool's route", () => {
    const element = either<typeof toolsOnly, typeof foundation>(toolsOnly, foundation);
    // @ts-expect-error -- one variant of the element has no screen for the tool's route
    assertType(createAppRouter({...options, screens: [foundation, element]}));
  });
});

// A route with two screens is found when the router is created, before the first screen.
describe('the router with a package twice', () => {
  it('stops a build for development', () => {
    expect(() => createAppRouter({...options, screens: [full, fullAgain]})).toThrow(
      'The route __root__ has two screens',
    );
  });

  it('stops a build for development for a screen beyond what the type of the bound screens shows', () => {
    const wider: BoundScreens<ToolRouteId> = full;

    expect(() => createAppRouter({...options, screens: [foundation, wider]})).toThrow(
      'The route __root__ has two screens',
    );
  });

  it('keeps the first screen and warns in a release build', async () => {
    function First(): ReactElement {
      return <p>first</p>;
    }
    vi.stubEnv('DEV', false);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    try {
      const Router = createAppRouter({
        ...options,
        history: atPopover(),
        screens: [certainly<RouteId>([{id: '/popover', component: First}, ...everyRouteBut('/popover')]), partial],
      });

      const screen = await render(<Router />);

      await expect.element(screen.getByText('first')).toBeVisible();
      expect(warn).toHaveBeenCalledExactlyOnceWith('The route /popover has two screens; only the first is shown');
    } finally {
      warn.mockRestore();
      vi.unstubAllEnvs();
    }
  });

  // A value can have more members than its type shows. Nothing reads what is given to load for a route without a loader.
  it('starts when an entry has a member that its type does not show', async () => {
    const wider = {id: '/popover', component: () => <p>popover</p>, load: 'no function'} as const;
    const narrowed: {id: '/popover'; component: () => ReactElement} = wider;
    const Router = createPackageRouter({...options, history: atPopover(), screens: [bind(narrowed)]});

    const screen = await render(<Router />);

    await expect.element(screen.getByText('popover')).toBeVisible();
  });
});

describe('the router with a route missing', () => {
  // A spread copies no method of a class, and TypeScript keeps it in the type of the copy.
  it('is not created when a copy of an entry lost what the loader runs', () => {
    class Root {
      readonly id = '__root__';
      readonly component = Outlet;
      load(): Promise<void> {
        return Promise.resolve();
      }
    }
    const entry: RouteEntry<'__root__'> = new Root();
    const copy: RouteEntry<'__root__'> = {...entry};

    expect(() => createPackageRouter({...options, screens: [bind(copy)]})).toThrow(
      'The screen of the route __root__ was bound without what its loader runs',
    );
  });

  it('is not created when a copy of an entry lost its component', () => {
    class Popover {
      readonly id = '/popover';
      component(): ReactElement {
        return <p>popover</p>;
      }
    }
    const entry: RouteEntry<'/popover'> = new Popover();
    const copy: RouteEntry<'/popover'> = {...entry};

    expect(() => bind(copy)).toThrow('The screen of the route /popover was bound without its component');
  });

  it('shows that no route matches below the route of a screen', async () => {
    function Root() {
      return <Outlet />;
    }
    const Router = createAppRouter({
      ...options,
      history: createMemoryHistory({initialEntries: ['/popover/unknown']}),
      screens: [
        certainly<RouteId>([
          {id: '__root__', component: Root, load: idle},
          {id: '/popover', component: () => <p>popover</p>},
          ...outlets(everyRouteId.filter(id => id !== '__root__' && id !== '/popover')),
        ]),
      ],
    });

    const screen = await render(<Router />);

    await expect.element(screen.getByText('Not Found')).toBeVisible();
    expect(screen.getByText('popover').query()).toBeNull();
  });

  // TypeScript keeps the type of a tuple whose elements are taken out.
  it('is not created when the list lost a screen after the type check knew it', () => {
    const screens: [typeof foundation, typeof toolsOnly] = [foundation, toolsOnly];
    screens.pop();

    expect(() => createAppRouter({...options, screens})).toThrow('has no screen');
  });

  it('does not type-check as a tuple written in place', () => {
    // @ts-expect-error -- every route but `/popover` has no screen
    expect(() => createAppRouter({...options, screens: [partial]})).toThrow('has no screen');
  });

  it('does not type-check as a readonly tuple', () => {
    const screens = [partial] as const;
    // @ts-expect-error -- every route but `/popover` has no screen
    expect(() => createAppRouter({...options, screens})).toThrow('has no screen');
  });

  it('does not type-check as an array of unknown length', () => {
    const screens = [partial];
    // @ts-expect-error -- the array could hold no package, and its package has one route only
    expect(() => createAppRouter({...options, screens})).toThrow('has no screen');
  });

  it('does not type-check as a union of tuples, one of them with a route missing', () => {
    const screens = either<[Full], [OneRoute]>([full], [partial]);
    // @ts-expect-error -- one member of the union has no screen for the other routes
    assertType(createAppRouter({...options, screens}));
  });

  it('does not type-check with a union in an element, one variant without every route', () => {
    const element = either<Full, OneRoute>(full, partial);
    // @ts-expect-error -- one variant of the element has no screen for the other routes
    assertType(createAppRouter({...options, screens: [element]}));
  });
});
