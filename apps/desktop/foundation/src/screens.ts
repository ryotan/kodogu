import {lazyRouteComponent} from '@tanstack/react-router';

import type {BoundScreens, FoundationRouteId} from '@kodogu/desktop-routing/router';

import {PopoverPendingLayout} from '#components/PopoverPendingLayout';
import type {FoundationContext} from '#hooks/useFoundationContext';
import {bindFoundationScreens} from '#hooks/useFoundationContext';
import {loadAppConfig} from '#loaders/loadAppConfig';
import {RootLayout} from '#screens/RootLayout';

// The screens of the foundation. Each screen but the root's is loaded when its route is first shown, as
// the router's automatic code splitting did while the screens were in the route files; it splits only components that
// a route file names.
export function foundationScreens(context: FoundationContext): BoundScreens<FoundationRouteId> {
  return bindFoundationScreens(
    context,
    {
      id: '__root__',
      component: RootLayout,
      pendingComponent: PopoverPendingLayout,
      load: queryClient => loadAppConfig({queryClient, appConfigCommands: context.appConfigCommands}),
    },
    {id: '/_app', component: lazyRouteComponent(() => import('#screens/AppLayout'), 'AppLayout')},
    {id: '/_app/', component: lazyRouteComponent(() => import('#screens/StarterPage'), 'StarterPage')},
    {id: '/popover', component: lazyRouteComponent(() => import('#screens/PopoverLayout'), 'PopoverLayout')},
  );
}
