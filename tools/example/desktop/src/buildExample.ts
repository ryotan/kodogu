import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';
import type {ToolScreens} from '@kodogu/desktop-routing/router';

import {createGreetCommands} from '#commands/createGreetCommands';
import type {ExampleContext} from '#hooks/useExampleContext';
import {bindExampleScreens} from '#hooks/useExampleContext';
import {loadGreeting} from '#loaders/loadGreeting';
import {GreetingPage} from '#screens/GreetingPage';

// What the example's part for the desktop app needs from outside. The startup builds it and calls `buildExample`.
export type Dependencies = {
  invoke: Invoke;
};

// The example's components, built from its dependencies, that the startup puts into the application.
export type Example = {
  screens: ToolScreens<'/(tools)/example/'>;
};

export function buildExample({invoke}: Dependencies): Example {
  const context: ExampleContext = {greetCommands: createGreetCommands(invoke)};
  return {
    screens: bindExampleScreens(context, {
      id: '/(tools)/example/',
      component: GreetingPage,
      load: (queryClient, name) => loadGreeting(queryClient, context.greetCommands.greet, name),
    }),
  };
}
