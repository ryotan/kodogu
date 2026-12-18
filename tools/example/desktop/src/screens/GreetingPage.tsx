import type {ReactElement} from 'react';

import {useSuspenseQuery} from '@tanstack/react-query';

import {greetingQuery} from '#commands/createGreetCommands';
import {useExampleContext} from '#hooks/useExampleContext';

export function GreetingPage(): ReactElement {
  const {greetCommands} = useExampleContext();
  const {data: greeting} = useSuspenseQuery(greetingQuery(greetCommands.greet, 'KoDoGu'));
  return <p>{greeting}</p>;
}
