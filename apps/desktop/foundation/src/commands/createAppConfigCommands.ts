import type {AppConfig} from '#config';

import type {Invoke} from './Invoke';

// The commands of the Rust side that read and write the settings of the application.
export type AppConfigCommands = {
  get: () => Promise<AppConfig>;
  set: (config: AppConfig) => Promise<void>;
};

export function createAppConfigCommands(invoke: Invoke): AppConfigCommands {
  return {
    get: () => invoke<AppConfig>('get_config'),
    set: config => invoke<void>('set_config', {config}),
  };
}
