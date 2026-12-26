import type {QueryClient} from '@tanstack/react-query';

import type {AppConfigCommands} from '#commands/createAppConfigCommands';
import type {AppConfig} from '#config';
import {buildAppConfigQuery} from '#hooks/useAppConfig';

// Loads the settings into the cache before the first screen is shown.
export function loadAppConfig({
  queryClient,
  appConfigCommands,
}: {
  queryClient: QueryClient;
  appConfigCommands: AppConfigCommands;
}): Promise<AppConfig> {
  return queryClient.query({...buildAppConfigQuery(appConfigCommands.get), staleTime: 'static'});
}
