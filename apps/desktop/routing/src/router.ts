import type {ComponentType, ReactElement, ReactNode} from 'react';
import {createElement} from 'react';

import type {RouterHistory} from '@tanstack/history';
import type {QueryClient} from '@tanstack/react-query';
import {QueryClientProvider} from '@tanstack/react-query';
import type {AnyRoute, ErrorRouteComponent, NotFoundRouteComponent, RouteComponent} from '@tanstack/react-router';
import {createRouter, RouterProvider} from '@tanstack/react-router';

import {routeTree} from '#route-tree';

import type {RouteLoads, RouterContext} from './routeLoads.ts';
import {createRouterContext} from './routeLoads.ts';

// This package holds the route definitions and the router's type, and no screen. The router's type is registered
// here, in the package that every package with screens depends on.
function createBareRouter(
  context: RouterContext,
  defaultErrorComponent: ErrorRouteComponent,
  history: RouterHistory | undefined,
) {
  return createRouter({routeTree, context, defaultErrorComponent, history});
}

// A component that wraps a screen, such as the Provider of a React context.
export type Wrapper = (props: {children?: ReactNode}) => ReactElement;

type BareRouter = ReturnType<typeof createBareRouter>;

// The router of a test of one package, with everything that the package's screens need around it. It takes no props:
// what renders it has nothing left to give, and nothing to replace.
export type PackageRouter = () => ReactElement;

const complete: unique symbol = Symbol('a screen for every route');

// The router of a window. Only `createAppRouter` makes one, which has a screen for every route: the router of a
// package's test is not one.
export type AppRouter = PackageRouter & {readonly [complete]: true};

declare module '@tanstack/react-router' {
  // eslint-disable-next-line @typescript-eslint/consistent-type-definitions -- Register requires declaration merging.
  interface Register {
    router: BareRouter;
  }
}

export type {ErrorRouteComponent} from '@tanstack/react-router';

export type RouteId = keyof BareRouter['routesById'];

// What a route shows. Everything else about a route is in its definition.
export type RouteScreens = {
  component: RouteComponent;
  pendingComponent?: RouteComponent;
  errorComponent?: ErrorRouteComponent;
  notFoundComponent?: NotFoundRouteComponent;
};

// What a package gives for one route: the ID, what the route shows, and what its loader runs, which is there exactly when
// the route has an entry in `RouteLoads`. One member for each ID in TId, so that the ID decides the type of `load`.
export type RouteEntry<TId extends RouteId = RouteId> = {
  [K in TId]: RouteScreens & {readonly id: K} & (K extends keyof RouteLoads
      ? {load: NonNullable<RouteLoads[K]>}
      : {load?: never});
}[TId];

type ToolRouteId = Extract<RouteId, `/(tools)/${string}`>;
export type FoundationRouteId = Exclude<RouteId, ToolRouteId>;

// The page that the router shows for a route that failed, bound to the context of its package. It needs the router
// around it, so that it is no page for outside the router.
const insideRouter: unique symbol = Symbol('a page inside the router');
export type RouteErrorPage = ErrorRouteComponent & {readonly [insideRouter]: true};

type Load = (queryClient: QueryClient, ...rest: never[]) => unknown;
// What the router takes from an entry: the screens, each inside the Provider of the package, and what the loader runs.
type BoundEntry = {id: RouteId; screens: RouteScreens; load: Load | undefined};

// What the router reads of bound screens, which only this module can.
let entriesOf: (bound: BoundScreens<never>) => readonly BoundEntry[];

declare const certainlyHas: unique symbol;

// The screens of one package bound to its dependencies, each with what the loader of its route runs. A class with
// private fields, so that the type is nominal: only an instance is one, and nothing outside this module takes it apart.
// TId is the routes that it certainly has an entry for, so bound screens of fewer routes are not those of more.
// `bindScreens` of `@kodogu/desktop-injection` makes it with `of`; a package does not call that, a rule that review
// keeps.
export class BoundScreens<TId extends RouteId> {
  readonly #entries: readonly BoundEntry[];
  // Only in the type, which would not depend on TId otherwise.
  declare readonly [certainlyHas]: (id: TId) => void;

  private constructor(entries: readonly BoundEntry[]) {
    this.#entries = entries;
  }

  static of<const TEntries extends readonly RouteEntry[]>(
    entries: TEntries,
    Provider: Wrapper,
  ): BoundScreens<CertainIdsOf<TEntries>> {
    return new BoundScreens(entries.map(entry => boundEntry(entry, Provider)));
  }

  static {
    entriesOf = bound => bound.#entries;
  }
}

// Everything is taken from the entry here, so that a change to it later changes nothing that is shown.
//
// The type of an entry requires its members, but a copy can lack one: a spread leaves out the methods and getters of a
// class, and the type of the copy keeps them. A required one is looked for here and, for the loader, by the router.
function boundEntry(entry: Partial<RouteScreens> & {id: RouteId; load?: Load}, Provider: Wrapper): BoundEntry {
  const {id, component, pendingComponent, errorComponent, notFoundComponent, load} = entry;
  if (component === undefined) {
    throw new Error(`The screen of the route ${id} was bound without its component`);
  }
  return {
    id,
    screens: {
      component: within(Provider, component),
      ...(pendingComponent && {pendingComponent: within(Provider, pendingComponent)}),
      ...(errorComponent && {errorComponent: within(Provider, errorComponent)}),
      ...(notFoundComponent && {notFoundComponent: within(Provider, notFoundComponent)}),
    },
    // Called on the entry, which can be an object with methods.
    load: load && ((...rest) => load.call(entry, ...rest)),
  };
}

// The ID of an entry, or `never` when it is one of several, so that none of them certainly has the entry.
type CertainId<TId> = (TId extends unknown ? (id: TId) => void : never) extends (id: infer TCertain) => void
  ? TCertain
  : never;
// The routes that a list has an entry for at a position that the type knows: an array could be empty.
type PositionOf<TEntries> = Extract<keyof TEntries, `${number}`>;
type ListedIdsOf<TEntries extends readonly RouteEntry[]> = {
  [K in PositionOf<TEntries>]: CertainId<TEntries[K]['id']>;
}[PositionOf<TEntries>];
type UnlistedIdsOf<TEntries extends readonly RouteEntry[]> = TEntries extends unknown
  ? Exclude<RouteId, ListedIdsOf<TEntries>>
  : never;
// The routes that every member of a union of lists has an entry for.
export type CertainIdsOf<TEntries extends readonly RouteEntry[]> = Exclude<RouteId, UnlistedIdsOf<TEntries>>;

// The bound screens of a tool: every route whose ID starts with the prefix.
export type ToolScreens<TPrefix extends string> = BoundScreens<Extract<RouteId, `${TPrefix}${string}`>>;

// Binds the page of a failed route to the context of its package.
export function boundRouteErrorPage(Page: ErrorRouteComponent, Provider: Wrapper): RouteErrorPage {
  return Object.assign(within(Provider, Page), {[insideRouter]: true} as const);
}

type Preloaded = {preload?: () => Promise<void> | undefined};

// The component inside the Provider. A lazy one stays one that the router loads before it is shown. Its `preload` is read
// each time, because TanStack Router removes it when the component is loaded.
function within<TProps extends object>(
  Provider: Wrapper,
  Component: ComponentType<TProps> & Preloaded,
): ((props: TProps) => ReactElement) & Preloaded {
  function Within(props: TProps): ReactElement {
    return createElement(Provider, null, createElement(Component, props));
  }
  return Object.defineProperty(Within, 'preload', {get: () => Component.preload?.bind(Component)});
}

// The routes that an element certainly has a screen for: for a union, those that each member has.
type CertainRouteIdsOf<TBound> = [TBound] extends [BoundScreens<infer TId>] ? TId : never;
// For each member of a union of lists, and from the routes that each element certainly has, so that a list that may
// lack a package's screens is caught. An entry of `RouteLoads` for an ID that no route has counts as a route without a
// screen: its function would be asked of no package.
type MissingScreens<TScreens extends readonly BoundScreens<never>[]> = TScreens extends unknown
  ? Exclude<RouteId | keyof RouteLoads, {[K in keyof TScreens]: CertainRouteIdsOf<TScreens[K]>}[number]>
  : never;
// `unknown` when every route has a screen; otherwise a type that names the routes without one.
type EveryRouteHasAScreen<TScreens extends readonly BoundScreens<never>[]> = [MissingScreens<TScreens>] extends [never]
  ? unknown
  : {routesWithoutAScreen: MissingScreens<TScreens>};

// `unknown` for a list whose length the type knows, which the check above needs; otherwise a type that asks for one.
// An array whose length is only `number` could be empty.
type WrittenAsAList<TScreens extends readonly BoundScreens<never>[]> = number extends TScreens['length']
  ? {screensMustBeAListWrittenInPlace: never}
  : unknown;

export type AppRouterOptions<TScreens extends readonly BoundScreens<never>[]> = {
  // The one client of the window, which every package's hooks of TanStack Query read and the loaders fill.
  queryClient: QueryClient;
  defaultErrorComponent: RouteErrorPage;
  // The bound screens of every package, as a list written in the startup. A router cannot be created without a screen
  // for every route; a route with two screens is found when the router is created.
  screens: TScreens & WrittenAsAList<TScreens> & EveryRouteHasAScreen<TScreens>;
  // Where the router keeps its location: the window's own history unless given. A test gives one in memory.
  history?: RouterHistory;
};

// Creates the router of a window from the bound screens of every package. The type check finds a route without a screen;
// a list that was changed after the type check knew it is found here, before the first screen.
export function createAppRouter<const TScreens extends readonly BoundScreens<never>[]>(
  options: AppRouterOptions<TScreens>,
): AppRouter {
  const Router = createRouterOf(options, id => {
    throw new Error(`The route ${id} has no screen`);
  });
  return Object.assign(Router, {[complete]: true} as const);
}

// Creates the router of a test of one package, from that package's bound screens. A route without a screen renders only
// its child, and its loader gets `undefined`, so that the test names no screen of another package, and a tool that is
// added changes no test of another.
//
// The route objects belong to the module, so the last router that was created has its screens: a test creates its router
// after the router of the test before is done.
export function createPackageRouter(options: PackageRouterOptions): PackageRouter {
  return createRouterOf(options, () => ({screens: undefined, load: () => Promise.resolve()}));
}

export type PackageRouterOptions = {
  queryClient: QueryClient;
  defaultErrorComponent: ErrorRouteComponent;
  screens: readonly BoundScreens<never>[];
  history?: RouterHistory;
};

// Everything is taken from the options here, so that a change to them later changes nothing that is rendered.
function createRouterOf(
  {queryClient, defaultErrorComponent, screens, history}: PackageRouterOptions,
  withoutScreen: (id: RouteId) => {screens: undefined; load: Load},
): PackageRouter {
  const entries = screens.flatMap(entriesOf);
  const boundLoads: Record<string, ((...rest: never[]) => unknown) | undefined> = {};
  const router = createBareRouter(createRouterContext(boundLoads), defaultErrorComponent, history);

  for (const id of Object.keys(router.routesById) as RouteId[]) {
    const route: AnyRoute = router.routesById[id];
    const shown = onlyOne(
      id,
      entries.filter(entry => entry.id === id),
    );
    const {screens: shownScreens, load} = shown ?? withoutScreen(id);
    if (route.options.loader !== undefined && load === undefined) {
      throw new Error(`The screen of the route ${id} was bound without what its loader runs`);
    }
    // Every screen is written, so that none is left that an earlier router gave the route, as in the next test of a
    // file.
    route.update({...noScreens, ...shownScreens});
    // Bound to the client that the screens read, so that the loader fills their cache.
    boundLoads[id] = load && ((...rest) => load(queryClient, ...rest));
  }

  // No screen renders without the query client, which the type of the options requires.
  function Router(): ReactElement {
    return createElement(QueryClientProvider, {client: queryClient}, createElement(RouterProvider, {router}));
  }
  return Router;
}

const noScreens = {
  component: undefined,
  pendingComponent: undefined,
  errorComponent: undefined,
  notFoundComponent: undefined,
} satisfies Record<keyof RouteScreens, undefined>;

// The entry that is shown for a route.
//
// A route with two screens is treated as a command name in two packages is on the Rust side: a build for development
// stops before the first screen, and a release build keeps the first screen and warns. A debug build of the Tauri app is
// a build for development on both sides: its build of the WebView runs with `NODE_ENV=development`.
function onlyOne(id: RouteId, entries: readonly BoundEntry[]): BoundEntry | undefined {
  if (entries.length > 1) {
    if (import.meta.env.DEV) {
      throw new Error(`The route ${id} has two screens`);
    }
    console.warn(`The route ${id} has two screens; only the first is shown`);
  }
  return entries.length === 0 ? undefined : entries[0];
}
