import type {RouteId, ToolScreens} from '@kodogu/desktop-routing/router';

import {GreetingPage} from '#screens/GreetingPage';

const prefix = '/(tools)/example/';
export type ExampleRouteId = Extract<RouteId, `${typeof prefix}${string}`>;

// The screens of the example by route ID.
export const exampleScreenMap = {
  '/(tools)/example/': {component: GreetingPage},
} satisfies ToolScreens<typeof prefix>;
