import type {QueryClient} from '@tanstack/react-query';

import type {GreetCommands} from '#commands/createGreetCommands';
import {greetingQuery} from '#commands/createGreetCommands';

// Loads the greeting into the cache before the example's screen is shown.
export function loadGreeting(queryClient: QueryClient, greet: GreetCommands['greet'], name: string): Promise<string> {
  return queryClient.query(greetingQuery(greet, name));
}
