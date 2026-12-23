import type {ErrorComponentProps} from '@tanstack/react-router';

import {buildFoundation} from '@kodogu/desktop-foundation/buildFoundation';
import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';
import {createQueryClient} from '@kodogu/desktop-foundation/createQueryClient';
import type {BoundComponent} from '@kodogu/desktop-injection/definePackageContext';
import type {AppRouter} from '@kodogu/desktop-routing/router';
import {createAppRouter} from '@kodogu/desktop-routing/router';

// The Tauri application as the WebView sees it, which only the entry of the window has: as the Rust side assembles
// from `tauri::App`, this side assembles from these.
export type TauriApp = {
  invoke: Invoke;
};

// The assembled frontend of the desktop app: what the entry of the window renders.
export type DesktopFrontend = {
  Router: AppRouter;
  // The page of the error boundary around the router, outside every Provider that the router renders.
  AppErrorPage: BoundComponent<ErrorComponentProps>;
};

// Builds what the packages depend on, builds each package from it, and puts the packages' screens into the router.
export function assemble({invoke}: TauriApp): DesktopFrontend {
  const queryClient = createQueryClient();
  // The client follows the window's focus and the network for as long as the window lives: before the first loader
  // runs, and while the error page replaces the router and its `QueryClientProvider`.
  queryClient.mount();

  const foundation = buildFoundation({invoke});
  // A tool is built here in the same way, and its screens are added to `screens` below.

  const Router = createAppRouter({
    queryClient,
    defaultErrorComponent: foundation.RouteErrorPage,
    screens: [foundation.screens],
  });
  return {Router, AppErrorPage: foundation.AppErrorPage};
}
