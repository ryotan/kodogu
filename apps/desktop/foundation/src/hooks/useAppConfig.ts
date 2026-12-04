import type {QueryKey, QueryKeyWithDataTag, UnusedSkipTokenOptions} from '@tanstack/react-query';
import {queryOptions, useSuspenseQuery} from '@tanstack/react-query';

import type {AppConfigCommands} from '#commands/createAppConfigCommands';
import type {AppConfig} from '#config';
import {useFoundationContext} from '#hooks/useFoundationContext';

export type AppConfigQueryOptions<T = AppConfig> = Omit<
  Parameters<typeof queryOptions<AppConfig, Error, T>>[0],
  'queryKey' | 'queryFn' | 'staleTime' | 'gcTime'
>;

type AppConfigQuery<T> = UnusedSkipTokenOptions<AppConfig, Error, T> & QueryKeyWithDataTag<QueryKey, AppConfig>;

// The key of the query, for code that reads or writes the cache without loading.
export const appConfigQueryKey = buildAppConfigQuery(() => Promise.reject(new Error('not loaded here'))).queryKey;

export function buildAppConfigQuery<T = AppConfig>(
  get: AppConfigCommands['get'],
  opts?: AppConfigQueryOptions<T>,
): AppConfigQuery<T> {
  return queryOptions({
    queryKey: ['app-config'] as const,
    queryFn: get,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
    ...opts,
  });
}

export function useAppConfig<T = AppConfig>(select?: (config: AppConfig) => T): T {
  const {appConfigCommands} = useFoundationContext();
  const {data} = useSuspenseQuery(buildAppConfigQuery(appConfigCommands.get, {select}));
  return data;
}
