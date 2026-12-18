import {queryOptions} from '@tanstack/react-query';

import type {Invoke} from '@kodogu/desktop-foundation/commands/Invoke';

// The command of the example's part for the desktop app on the Rust side.
export type GreetCommands = {
  greet: (name: string) => Promise<string>;
};

export function createGreetCommands(invoke: Invoke): GreetCommands {
  return {greet: name => invoke<string>('greet_with_the_example', {name})};
}

// The query of the greeting for a name: its key and the function that loads it, in one place.
export function greetingQuery(greet: GreetCommands['greet'], name: string) {
  return queryOptions({queryKey: ['example', 'greeting', name] as const, queryFn: () => greet(name)});
}
