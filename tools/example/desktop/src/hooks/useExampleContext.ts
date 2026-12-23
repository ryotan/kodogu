import {definePackageContext} from '@kodogu/desktop-injection/definePackageContext';

import type {GreetCommands} from '#commands/createGreetCommands';

// What the example's hooks and components use. `buildExample` builds it from the example's dependencies.
export type ExampleContext = {
  readonly greetCommands: GreetCommands;
};

export const {usePackageContext: useExampleContext, bindScreens: bindExampleScreens} =
  definePackageContext<ExampleContext>('the example');
