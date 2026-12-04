import {createConfig, importsOfProviderFiles} from '@kodogu/eslint-config';

export default [
  ...createConfig(import.meta.dirname),
  // The one place that renders the query client's Provider.
  {name: '#kodogu/routing/query-client-provider', files: ['src/router.ts'], rules: importsOfProviderFiles},
];
