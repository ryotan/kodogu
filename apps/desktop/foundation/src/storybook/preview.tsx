import '@radix-ui/themes/styles.css';
import '../main.css';
import './radix-ui-theme.css';

import type {FC, ReactElement, ReactNode} from 'react';

import {QueryClientProvider} from '@tanstack/react-query';

import {Theme} from '@radix-ui/themes';

import type {Preview} from '@storybook/react-vite';

import {createQueryClient} from '#createQueryClient';
import type {FoundationContext} from '#hooks/useFoundationContext';
import {FoundationContextProvider} from '#hooks/useFoundationContext';
import {fakeFoundationContext} from '#hooks/useFoundationContext.fixture';
import {useStable} from '#hooks/useStable';

// The decorators and parameters of the stories of the desktop app. The `.storybook/preview.tsx` of `foundation` and of
// each tool spreads them and adds its own mocks.

// The context of the foundation in stories, built once for each story. A client per story keeps one story's cached
// data and errors out of the others. A story replaces a part of the context with its parameter `foundationContext`,
// for example with a spy that its play function reads.
function StoryFoundationContext({
  given,
  children,
}: {
  given: Partial<FoundationContext> | undefined;
  children: ReactNode;
}): ReactElement {
  const queryClient = useStable(createQueryClient);
  const context = useStable(() =>
    fakeFoundationContext({
      popoverCommands: {resize: () => Promise.resolve()},
      ...given,
    }),
  );
  return (
    <QueryClientProvider client={queryClient}>
      <FoundationContextProvider context={context}>{children}</FoundationContextProvider>
    </QueryClientProvider>
  );
}

export const preview: Preview = {
  parameters: {
    controls: {
      matchers: {
        color: /(background|color)$/i,
        date: /Date$/i,
      },
    },
  },
  decorators: [
    (Story: FC, {parameters}) => {
      return (
        <StoryFoundationContext given={parameters.foundationContext as Partial<FoundationContext> | undefined}>
          <Theme panelBackground='solid'>
            <Story />
          </Theme>
        </StoryFoundationContext>
      );
    },
  ],
};
