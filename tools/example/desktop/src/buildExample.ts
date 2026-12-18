import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';
import type {BoundScreens} from '@kodogu/desktop-routing/router';

import {createGreetCommands} from '#commands/createGreetCommands';
import type {ExampleContext} from '#hooks/useExampleContext';
import {bindExampleScreens} from '#hooks/useExampleContext';
import type {ExampleRouteId} from '#screens';
import {exampleScreenMap} from '#screens';

// What the example's part for the desktop app needs from outside. The startup builds it and calls `buildExample`.
export type Dependencies = {
  invoke: Invoke;
};

// The example's components, built from its dependencies, that the startup puts into the application.
export type Example = {
  screens: BoundScreens<ExampleRouteId>;
};

export function buildExample({invoke}: Dependencies): Example {
  const context: ExampleContext = {greetCommands: createGreetCommands(invoke)};
  return {screens: bindExampleScreens(context, exampleScreenMap)};
}
