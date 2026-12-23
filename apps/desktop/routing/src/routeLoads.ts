import type {QueryClient} from '@tanstack/react-query';
import type {LoaderFnContext} from '@tanstack/react-router';

// What the loader of each route runs, by the ID of the route, so that the route definitions import no function of the
// packages that hold screens. A package gives the functions of its routes where it binds its screens, and its screens
// are not bound without them. The definition of a tool's route adds its own entry by merging: a tool changes no file
// but its own.
// eslint-disable-next-line @typescript-eslint/consistent-type-definitions -- Merging requires an interface.
export interface RouteLoads {
  // Runs before the first screen is shown.
  __root__: (queryClient: QueryClient) => Promise<unknown>;
}

// A function of `RouteLoads` bound to the query client that the screens read.
type BoundToClient<TLoad> = TLoad extends (queryClient: QueryClient, ...rest: infer TRest) => infer TResult
  ? (...rest: TRest) => TResult
  : never;

type LoadOf<TId> = TId extends keyof RouteLoads ? BoundToClient<RouteLoads[TId]> : never;

// The functions of the routes, each bound to the client. A test of one route gives that route's alone.
export type BoundLoads = {readonly [K in keyof RouteLoads]?: LoadOf<K>};

const boundLoads: unique symbol = Symbol('what the loaders run');

// The router's context. Only `loadOf` reads it, so that a loader finds the function of its own route and no other.
export type RouterContext = {readonly [boundLoads]: BoundLoads};

// Makes the router's context from the functions, by the ID of the route.
export function createRouterContext(loads: BoundLoads): RouterContext {
  return {[boundLoads]: loads};
}

// The ID of the route whose loader is called with TArgument, as TanStack Router types it.
type RouteIdOf<TArgument> =
  TArgument extends LoaderFnContext<
    infer _Register,
    infer _Parent,
    infer TId,
    infer _Params,
    infer _Deps,
    infer _Context,
    infer _RouteContext,
    infer _BeforeLoad,
    infer _Middlewares,
    infer _Handlers
  >
    ? TId
    : never;

// The function that the package of the route gave for its loader. The route is the one that TanStack Router calls the
// loader for, so a route definition repeats no ID that could be another route's.
export function loadOf<TArgument extends {context: RouterContext; route: {id: string}}>(
  argument: TArgument &
    (RouteIdOf<TArgument> extends keyof RouteLoads ? unknown : {routeHasNoEntryInRouteLoads: never}),
): LoadOf<RouteIdOf<TArgument>> {
  const {id} = argument.route;
  const load = (argument.context[boundLoads] as Readonly<Partial<Record<string, unknown>>>)[id];
  if (load === undefined) {
    throw new Error(`The screen of the route ${id} was bound without what its loader runs`);
  }
  return load as LoadOf<RouteIdOf<TArgument>>;
}
