import {createConfig} from '@kodogu/eslint-config';

export default [
  ...createConfig(import.meta.dirname),
  // The one place that reads a package's context.
  {
    name: '#kodogu/injection/mechanism',
    files: ['src/definePackageContext.tsx'],
    rules: {'no-restricted-imports': 'off'},
  },
];
