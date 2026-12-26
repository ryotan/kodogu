import {definePackageContext} from '@kodogu/desktop-injection/definePackageContext';

import type {AppConfigCommands} from '#commands/createAppConfigCommands';
import type {PopoverCommands} from '#commands/createPopoverCommands';

// What the foundation's hooks and components use. `buildFoundation` builds it from the foundation's dependencies.
export type FoundationContext = {
  readonly appConfigCommands: AppConfigCommands;
  readonly popoverCommands: PopoverCommands;
};

export const {
  usePackageContext: useFoundationContext,
  bindScreens: bindFoundationScreens,
  bindRouteErrorPage: bindFoundationRouteErrorPage,
  bindComponent: bindFoundationComponent,
  ContextProvider: FoundationContextProvider,
} = definePackageContext<FoundationContext>('the foundation');
