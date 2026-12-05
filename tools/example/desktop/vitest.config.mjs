import {definePackageConfig} from '@kodogu/vitest-config';

// The example's routes are in the route tree for tests only, which the condition selects.
export default definePackageConfig(import.meta.dirname, {conditions: ['kodogu-example-routes']});
