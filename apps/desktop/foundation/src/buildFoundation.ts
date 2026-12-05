import type {ComponentType} from 'react';

import type {QueryClient} from '@tanstack/react-query';
import type {ErrorComponentProps, ErrorRouteComponent} from '@tanstack/react-router';

import type {BoundScreens, FoundationRouteId} from '@kodogu/desktop-routing/router';

import {createAppConfigCommands} from '#commands/createAppConfigCommands';
import {createPopoverCommands} from '#commands/createPopoverCommands';
import type {Invoke} from '#commands/Invoke';
import {AppErrorPage} from '#components/AppErrorPage';
import {PopoverRouteErrorPage} from '#components/PopoverRouteErrorPage';
import type {FoundationContext} from '#hooks/useFoundationContext';
import {bindFoundationComponent, bindFoundationScreens} from '#hooks/useFoundationContext';
import {loadAppConfig} from '#loaders/loadAppConfig';
import {foundationScreenMap} from '#screens';

// What the foundation needs from outside. The startup builds it and calls `buildFoundation`.
export type Dependencies = {
  invoke: Invoke;
};

// The foundation's components, built from its dependencies, that the startup puts into the application.
export type Foundation = {
  screens: BoundScreens<FoundationRouteId>;
  // Fills the cache of the client that the router gives it, which is the one its screens read.
  loadBeforeFirstScreen: (queryClient: QueryClient) => Promise<unknown>;
  // The page of a route that failed, which the router renders inside the Providers of every package.
  RouteErrorPage: ErrorRouteComponent;
  // The page of the error boundary around the router, which is outside the router and so outside its Providers.
  AppErrorPage: ComponentType<ErrorComponentProps>;
};

export function buildFoundation({invoke}: Dependencies): Foundation {
  const context: FoundationContext = {
    appConfigCommands: createAppConfigCommands(invoke),
    popoverCommands: createPopoverCommands(invoke),
  };
  return {
    screens: bindFoundationScreens(context, foundationScreenMap),
    loadBeforeFirstScreen: queryClient => loadAppConfig({queryClient, appConfigCommands: context.appConfigCommands}),
    RouteErrorPage: PopoverRouteErrorPage,
    AppErrorPage: bindFoundationComponent(context, AppErrorPage),
  };
}
