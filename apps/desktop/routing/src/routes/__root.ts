import {createRootRouteWithContext} from '@tanstack/react-router';

export type RouterContext = {
  // Runs before the first screen is shown. `createAppRouter` binds it to the query client of its options, so the
  // context holds no client that `RouterProvider` could replace apart from the screens'. The package that creates the
  // router supplies it, so that the route definitions import no function of the packages that hold screens.
  loadBeforeFirstScreen: () => Promise<unknown>;
};

export const Route = createRootRouteWithContext<RouterContext>()({
  loader: ({context}) => context.loadBeforeFirstScreen(),
});
