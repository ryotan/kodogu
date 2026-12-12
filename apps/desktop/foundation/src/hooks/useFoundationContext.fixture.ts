import type {FoundationContext} from '#hooks/useFoundationContext';

// The context of the foundation for a test or a story: what it gives, and for the rest a command that fails when it
// is called, so that a test does not reach Tauri without saying so. `FoundationContextProvider` renders in it.
export function fakeFoundationContext(given: Partial<FoundationContext> = {}): FoundationContext {
  const notGiven = (name: string) => () => Promise.reject(new Error(`${name} was not given to this test`));
  return {
    appConfigCommands: {get: notGiven('appConfigCommands.get'), set: notGiven('appConfigCommands.set')},
    popoverCommands: {resize: notGiven('popoverCommands.resize')},
    ...given,
  };
}
