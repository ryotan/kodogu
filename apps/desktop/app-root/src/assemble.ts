import type {ComponentType} from 'react';

import type {ErrorComponentProps} from '@tanstack/react-router';

import {buildFoundation} from '@kodogu/desktop-foundation/buildFoundation';
import {createQueryClient} from '@kodogu/desktop-foundation/createQueryClient';
import type {AppRouter} from '@kodogu/desktop-routing/router';
import {createAppRouter} from '@kodogu/desktop-routing/router';
import type {invoke} from '@tauri-apps/api/core';

// The Tauri application as the WebView sees it, which only the entry of the window has: as the Rust side assembles
// from `tauri::App`, this side assembles from these.
export type TauriApp = {
  invoke: typeof invoke;
};

// The assembled frontend of the desktop app: what the entry of the window renders.
export type DesktopFrontend = {
  router: AppRouter;
  // The page of the error boundary around the router.
  AppErrorPage: ComponentType<ErrorComponentProps>;
};

// Builds what the packages depend on, builds each package from it, and puts the packages' screens into the router.
export function assemble({invoke}: TauriApp): DesktopFrontend {
  const queryClient = createQueryClient();
  // The client follows the window's focus and the network for as long as the window lives: before the first loader
  // runs, and while the error page replaces the router and its `QueryClientProvider`.
  queryClient.mount();

  const foundation = buildFoundation({invoke});
  // A tool is built here in the same way, and its screens are added to `screens` below.

  const router = createAppRouter({
    queryClient,
    context: {loadBeforeFirstScreen: foundation.loadBeforeFirstScreen},
    defaultErrorComponent: foundation.RouteErrorPage,
    screens: [foundation.screens],
  });
  return {router, AppErrorPage: foundation.AppErrorPage};
}
