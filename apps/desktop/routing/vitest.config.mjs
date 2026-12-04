import {definePackageConfig} from '@kodogu/vitest-config';

// The tests use the route tree for tests, which has the example's route as a tool's route, as the types do.
export default definePackageConfig(import.meta.dirname, {conditions: ['kodogu-example-routes']});
