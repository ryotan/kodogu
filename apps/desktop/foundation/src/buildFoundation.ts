import type {ErrorComponentProps} from '@tanstack/react-router';

import type {BoundComponent} from '@kodogu/desktop-injection/definePackageContext';
import type {BoundScreens, FoundationRouteId, RouteErrorPage} from '@kodogu/desktop-routing/router';

import {createAppConfigCommands} from '#commands/createAppConfigCommands';
import {createPopoverCommands} from '#commands/createPopoverCommands';
import type {Invoke} from '#commands/Invoke';
import {AppErrorPage} from '#components/AppErrorPage';
import {PopoverRouteErrorPage} from '#components/PopoverRouteErrorPage';
import type {FoundationContext} from '#hooks/useFoundationContext';
import {bindFoundationComponent, bindFoundationRouteErrorPage} from '#hooks/useFoundationContext';
import {foundationScreens} from '#screens';

// What the foundation needs from outside. The startup builds it and calls `buildFoundation`.
export type Dependencies = {
  invoke: Invoke;
};

// The foundation's components, built from its dependencies, that the startup puts into the application.
export type Foundation = {
  screens: BoundScreens<FoundationRouteId>;
  // The page of a route that failed, bound to the foundation as its screens are. It needs the router around it.
  RouteErrorPage: RouteErrorPage;
  // The page of the error boundary around the router, which works without the router.
  AppErrorPage: BoundComponent<ErrorComponentProps>;
};

export function buildFoundation({invoke}: Dependencies): Foundation {
  const context: FoundationContext = {
    appConfigCommands: createAppConfigCommands(invoke),
    popoverCommands: createPopoverCommands(invoke),
  };
  return {
    screens: foundationScreens(context),
    RouteErrorPage: bindFoundationRouteErrorPage(context, PopoverRouteErrorPage),
    AppErrorPage: bindFoundationComponent(context, AppErrorPage),
  };
}
