import type {ReactElement, ReactNode} from 'react';
import {createElement} from 'react';

import type {QueryClient} from '@tanstack/react-query';
import {QueryClientProvider} from '@tanstack/react-query';
import type {AnyRoute, ErrorRouteComponent, RouteComponent} from '@tanstack/react-router';
import {createRouter} from '@tanstack/react-router';

import {routeTree} from '#route-tree';

import type {RouterContext} from './routes/__root.ts';

export type {RouterContext} from './routes/__root.ts';

// What the startup gives for the router's context: the loader takes the client that the router gives the screens.
export type LoaderContext = {
  loadBeforeFirstScreen: (queryClient: QueryClient) => Promise<unknown>;
};

// This package holds the route definitions and the router's type, and no screen. The router's type is registered
// here, in the package that every package with screens depends on.
function createBareRouter(context: RouterContext, defaultErrorComponent: ErrorRouteComponent, Wrap?: Wrapper) {
  return createRouter({routeTree, context, defaultErrorComponent, Wrap});
}

// A component that wraps the router, such as the Provider of a React context.
export type Wrapper = (props: {children?: ReactNode}) => ReactElement;

export type AppRouter = ReturnType<typeof createBareRouter>;

declare module '@tanstack/react-router' {
  // eslint-disable-next-line @typescript-eslint/consistent-type-definitions -- Register requires declaration merging.
  interface Register {
    router: AppRouter;
  }
}

export type RouteId = keyof AppRouter['routesById'];

type UpdatableOptions<TId extends RouteId> = Parameters<AppRouter['routesById'][TId]['update']>[0];

// One entry, with a screen, for every route in TId.
// `never` when the route IDs are not known: a package that reads this package's declarations sees the router as `any`
// if a module that the declarations name cannot be resolved from there, and no map satisfies `never`.
export type ScreenMap<TId extends RouteId> = string extends RouteId
  ? never
  : {[K in TId]: UpdatableOptions<K> & {component: RouteComponent}};

type ToolRouteId = Extract<RouteId, `/(tools)/${string}`>;
export type FoundationRouteId = Exclude<RouteId, ToolRouteId>;

// The map a tool returns: every route whose ID starts with the prefix.
export type ToolScreens<TPrefix extends string> = ScreenMap<Extract<RouteId, `${TPrefix}${string}`>>;
// The map the foundation returns: every route that is not a tool's.
export type FoundationScreens = ScreenMap<FoundationRouteId>;

// What the router reads of bound screens, which only this module can.
let contentsOf: (bound: BoundScreens<never>) => {
  screens: Readonly<Record<string, unknown>>;
  Provider: Wrapper;
};

// The screens of one package bound to its dependencies: the Provider injects them into the screens. A package hands
// its screens out only in this form, so that the router never shows a screen without its dependencies. A class with
// private fields, so that the type is nominal: only an instance is one, no structural view or alias of another value
// is, and nothing outside this module reads or replaces its map or its Provider. The route IDs are in the type of the
// map, so a value for fewer routes is not one for more. The constructor is public, for `bindScreens`; a package calls
// `bindScreens` of its own context and not the constructor, a rule that review keeps. Only a package has its map, so
// only it could pair the map with another Provider.
export class BoundScreens<TId extends RouteId> {
  readonly #screens: ScreenMap<TId>;
  readonly #Provider: Wrapper;

  // For `bindScreens` of `@kodogu/desktop-injection`, which pairs a package's map of screens with its Provider.
  constructor(screens: ScreenMap<TId>, Provider: Wrapper) {
    this.#screens = screens;
    this.#Provider = Provider;
  }

  static {
    contentsOf = bound => ({screens: bound.#screens, Provider: bound.#Provider});
  }
}

// The routes that an element has a screen for in every one of its variants: the intersection of the route IDs of
// each member of a union, and the route IDs themselves for one bound screens.
type CertainRouteIdsOf<TBound> = (TBound extends BoundScreens<infer TId> ? (id: TId) => void : never) extends (
  id: infer TCertain,
) => void
  ? TCertain
  : never;
// For each member of a union of lists, and from the routes that each element certainly has, so that a list that may
// lack a package's screens is caught.
type MissingScreens<TScreens extends readonly BoundScreens<never>[]> = TScreens extends unknown
  ? Exclude<RouteId, {[K in keyof TScreens]: CertainRouteIdsOf<TScreens[K]>}[number]>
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
  // The one client of the window, which every package's hooks of TanStack Query read and the root loader fills.
  queryClient: QueryClient;
  context: LoaderContext;
  defaultErrorComponent: ErrorRouteComponent;
  // The bound screens of every package, as a list written in the startup. A router cannot be created without a screen
  // for every route; a route with two screens is found when the router is created.
  screens: TScreens & WrittenAsAList<TScreens> & EveryRouteHasAScreen<TScreens>;
};

function isRouteId(router: AppRouter, id: string): id is RouteId {
  return id in router.routesById;
}

export function createAppRouter<const TScreens extends readonly BoundScreens<never>[]>({
  queryClient,
  context,
  defaultErrorComponent,
  screens,
}: AppRouterOptions<TScreens>): AppRouter {
  // The Provider of every package wraps the whole router: the dependencies of one package do not depend on another's.
  // The first package's Provider is the innermost, so that where two packages provide one React context, as a package
  // added twice does, the screens read the first package's, whose screens a release build keeps. The query client's
  // Provider is outside them all: no screen renders without it, which the type of the options requires.
  function Wrap({children}: {children?: ReactNode}): ReactElement {
    return createElement(
      QueryClientProvider,
      {client: queryClient},
      screens.reduce<ReactNode>((inner, bound) => createElement(contentsOf(bound).Provider, null, inner), children),
    );
  }
  // The loader is bound to the client of `Wrap` here, so that it fills the cache that the screens read.
  const router = createBareRouter(
    {loadBeforeFirstScreen: () => context.loadBeforeFirstScreen(queryClient)},
    defaultErrorComponent,
    Wrap,
  );
  for (const [id, options] of screensById(screens)) {
    if (!isRouteId(router, id)) {
      throw new Error(`No route has the ID ${id}`);
    }
    const route: AnyRoute = router.routesById[id];
    route.update(options as Parameters<AnyRoute['update']>[0]);
  }
  return router;
}

// The screen of each route, from every key of the map that each bound screens were made with, which can be more than
// their type shows. A route with two screens is treated as a command name in two packages is on the Rust side: a
// build for development stops before the first screen, and a release build keeps the first screen and warns. A debug
// build of the Tauri app is a build for development on both sides: its build of the WebView runs with
// `NODE_ENV=development`.
function screensById(screens: readonly BoundScreens<never>[]): Map<string, unknown> {
  const byId = new Map<string, unknown>();
  const maps = screens.map(bound => contentsOf(bound).screens);
  for (const [id, options] of maps.flatMap(map => Object.entries(map))) {
    if (!byId.has(id)) {
      byId.set(id, options);
    } else if (import.meta.env.DEV) {
      throw new Error(`The route ${id} has a screen in two packages`);
    } else {
      console.warn(`The route ${id} has a screen in two packages; the first one is shown`);
    }
  }
  return byId;
}
