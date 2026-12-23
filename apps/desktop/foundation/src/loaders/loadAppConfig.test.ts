import {beforeEach, describe, expect, it, vi} from 'vitest';

import {QueryClient} from '@tanstack/react-query';
import {createMemoryHistory, createRouter} from '@tanstack/react-router';

import {createRouterContext} from '@kodogu/desktop-routing/routeLoads';
import {Route} from '@kodogu/desktop-routing/routes/__root';

import type {AppConfigCommands} from '#commands/createAppConfigCommands';
import {appConfigQueryKey} from '#hooks/useAppConfig';
import {loadAppConfig} from '#loaders/loadAppConfig';

// The loader receives this in place of the command that calls Tauri.
const mockGetConfig = vi.fn<AppConfigCommands['get']>();

// The loader hands whatever `get_config` returned straight to the cache, so an opaque payload states
// what is under test more clearly than a full AppConfig fixture would.
const configFromIpc = {marker: 'app-config'} as unknown as Awaited<ReturnType<AppConfigCommands['get']>>;

// The router starts at the root route, with what its loader finds in the context. The routes that are shown below it at
// this address have no loader, so nothing else is given.
const loadRootRoute = (queryClient: QueryClient) =>
  createRouter({
    routeTree: Route,
    context: createRouterContext({
      __root__: () => loadAppConfig({queryClient, appConfigCommands: {get: mockGetConfig, set: vi.fn()}}),
    }),
    history: createMemoryHistory({initialEntries: ['/']}),
  }).load();

describe('root route loader', () => {
  beforeEach(() => {
    mockGetConfig.mockReset();
    mockGetConfig.mockResolvedValue(configFromIpc);
  });

  it('loads the app config into the cache', async () => {
    const queryClient = new QueryClient();

    await loadRootRoute(queryClient);

    expect(mockGetConfig).toHaveBeenCalledTimes(1);
    expect(queryClient.getQueryData(appConfigQueryKey)).toEqual(configFromIpc);
  });

  it('keeps serving the cached config after the query has been invalidated', async () => {
    const queryClient = new QueryClient();
    await loadRootRoute(queryClient);
    await queryClient.invalidateQueries({queryKey: appConfigQueryKey});

    // A fresh router always runs its loaders — the test above is what guarantees that — so a single
    // fetch here means the loader ran and chose the cache, rather than never running at all.
    await loadRootRoute(queryClient);

    expect(queryClient.getQueryData(appConfigQueryKey)).toEqual(configFromIpc);
    expect(mockGetConfig).toHaveBeenCalledTimes(1);
  });
});
