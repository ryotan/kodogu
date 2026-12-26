import type {QueryClient} from '@tanstack/react-query';
import {createFileRoute} from '@tanstack/react-router';

import {loadOf} from '#routeLoads';

declare module '#routeLoads' {
  // eslint-disable-next-line @typescript-eslint/consistent-type-definitions -- A tool adds its entry by merging.
  interface RouteLoads {
    '/(tools)/example/': (queryClient: QueryClient, name: string) => Promise<unknown>;
  }
}

export const Route = createFileRoute('/(tools)/example/')({
  loader: argument => loadOf(argument)('KoDoGu'),
});
