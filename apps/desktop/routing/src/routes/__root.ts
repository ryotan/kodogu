import {createRootRouteWithContext} from '@tanstack/react-router';

import type {RouterContext} from '#routeLoads';
import {loadOf} from '#routeLoads';

export const Route = createRootRouteWithContext<RouterContext>()({
  loader: argument => loadOf(argument)(),
});
