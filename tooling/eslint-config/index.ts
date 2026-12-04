import vitest from '@vitest/eslint-plugin';

import query from '@tanstack/eslint-plugin-query';
import router from '@tanstack/eslint-plugin-router';

import {fixupPluginRules} from '@eslint/compat';
import eslint from '@eslint/js';
import type {Linter} from 'eslint';
import {defineConfig, globalIgnores} from 'eslint/config';
import react from 'eslint-plugin-react';
import * as hooks from 'eslint-plugin-react-hooks';
import storybook from 'eslint-plugin-storybook';
import * as tslint from 'typescript-eslint';

const name =
  (name: string) =>
  <T extends object>(config: T) => ({name, ...config});
// The files of `typescript-eslint`'s `eslintRecommended`, whose type does not declare them.
const tsFiles = ['**/*.ts', '**/*.tsx', '**/*.mts', '**/*.cts'];
// The last config of `configs` called `name`; a missing one is an error, so that a renamed config of a plugin is noticed.
const named = <T extends {name?: string}>(configs: readonly T[], name: string): T => {
  const config = configs.findLast(e => e.name === name);
  if (config === undefined) {
    throw new Error(`No config called ${name}`);
  }
  return config;
};
const ts = <T extends object>(config: T) => ({...config, files: tsFiles});
// Files that may build a package's context themselves and render in it.
const testsAndStories = [
  '**/*.test.ts',
  '**/*.test.tsx',
  '**/*.spec.ts',
  '**/*.spec.tsx',
  '**/*.story.tsx',
  '**/*.fixture.ts',
  '**/*.fixture.tsx',
  '**/storybook/**',
  '.storybook/**',
];
const reactContext = {
  name: 'react',
  // The default import as well: `React.useContext` reads a context as the named import does.
  importNames: ['useContext', 'use', 'default'],
  message: "Read the package's context with the hook that `definePackageContext` returns.",
};
const queryClientProvider = {
  name: '@tanstack/react-query',
  importNames: ['QueryClientProvider'],
  message: "The router renders the window's one `QueryClientProvider` around every package's screens.",
};

// The imports that a file may not have where it renders Providers of its own: in tests, in stories, and in the router
// of `@kodogu/desktop-routing`, which renders the query client's.
export const importsOfProviderFiles = {'no-restricted-imports': ['error', {paths: [reactContext]}]} as const;

// The configuration that every TypeScript package of the repository uses. `dirname` is the directory of the
// package's own `eslint.config.mjs`.
export function createConfig(dirname: string) {
  return defineConfig([
    globalIgnores([
      'src-tauri',
      '!.storybook',
      '**/node_modules',
      '**/dist',
      '**/coverage',
      '**/storybook-static',
      '**/test-results',
      '**/.vitest-attachments',
    ]),
    name('#setup/typescript-react')(
      ts({
        settings: {
          react: {
            version: 'detect',
          },
        },
        languageOptions: {
          parserOptions: {
            projectService: true,
            tsconfigRootDir: dirname,
          },
        },
      }),
    ),
    name('eslint/recommended')(eslint.configs.recommended),
    name('react/recommended')(ts({...react.configs.flat.recommended, plugins: {react: fixupPluginRules(react)}})),
    name('react/jsx-runtime')(ts({...react.configs.flat['jsx-runtime'], plugins: {react: fixupPluginRules(react)}})),
    name('vitest/recommended')({
      files: ['**/*.test.ts', '**/*.test.tsx'], // or any other pattern
      plugins: {vitest},
      rules: {...vitest.configs.recommended.rules},
      settings: {vitest: {typecheck: true}},
      languageOptions: {globals: {...vitest.environments.env.globals}},
    }),
    name('#customise/react/recommended')(
      ts({
        rules: {
          'react/destructuring-assignment': 'error',
          'react/function-component-definition': [
            'error',
            {
              namedComponents: 'function-declaration',
              unnamedComponents: 'arrow-function',
            },
          ],
          'react/hook-use-state': 'error',
          'react/jsx-boolean-value': 'error',
          'react/jsx-pascal-case': 'error',
          'react/jsx-sort-props': 'error',
        },
      }),
    ),
    ts(hooks.configs.flat['recommended-latest']),
    ts(tslint.configs.base),
    ts(tslint.configs.eslintRecommended),
    ts(named(tslint.configs.recommendedTypeChecked, 'typescript-eslint/recommended-type-checked')),
    ts(named(tslint.configs.strictTypeChecked, 'typescript-eslint/strict-type-checked')),
    ts(named(tslint.configs.stylisticTypeChecked, 'typescript-eslint/stylistic-type-checked')),
    ...query.configs['flat/recommended'].map(ts),
    ...router.configs['flat/recommended'].map(ts).map(name('tanstack/router/flat/recommended')),
    ...(storybook.configs['flat/recommended'] as Linter.Config[]),
    ...(storybook.configs['flat/csf-strict'] as Linter.Config[]),
    name('#customise/typescript-eslint/stylistic-type-checked')(
      ts({
        rules: {
          // https://typescript-eslint.io/rules/consistent-type-definitions
          '@typescript-eslint/consistent-type-definitions': ['error', 'type'],
        },
      }),
    ),
    name('#disable/eslint/recommended')(
      ts({
        rules: {
          // TypeScript (tsc)
          'no-delete-var': 'off',
          'no-invalid-regexp': 'off',

          // Biome.js
          'constructor-super': 'off',
          'for-direction': 'off',
          'getter-return': 'off',
          'no-async-promise-executor': 'off',
          'no-case-declarations': 'off',
          'no-class-assign': 'off',
          'no-compare-neg-zero': 'off',
          'no-cond-assign': 'off',
          'no-const-assign': 'off',
          'no-constant-condition': 'off',
          'no-control-regex': 'off',
          'no-debugger': 'off',
          'no-dupe-args': 'off',
          'no-dupe-class-members': 'off',
          'no-dupe-keys': 'off',
          'no-duplicate-case': 'off',
          'no-empty': 'off',
          'no-empty-character-class': 'off',
          'no-empty-pattern': 'off',
          'no-ex-assign': 'off',
          'no-extra-boolean-cast': 'off',
          'no-extra-semi': 'off',
          'no-fallthrough': 'off',
          'no-func-assign': 'off',
          'no-global-assign': 'off',
          'no-import-assign': 'off',
          'no-inner-declarations': 'off',
          'no-loss-of-precision': 'off',
          'no-misleading-character-class': 'off',
          'no-mixed-spaces-and-tabs': 'off',
          'no-new-symbol': 'off',
          'no-nonoctal-decimal-escape': 'off',
          'no-obj-calls': 'off',
          'no-octal': 'off',
          'no-prototype-builtins': 'off',
          'no-redeclare': 'off',
          'no-regex-spaces': 'off',
          'no-self-assign': 'off',
          'no-setter-return': 'off',
          'no-shadow-restricted-names': 'off',
          'no-sparse-arrays': 'off',
          'no-this-before-super': 'off',
          'no-undef': 'off',
          'no-unexpected-multiline': 'off',
          'no-unreachable': 'off',
          'no-unsafe-finally': 'off',
          'no-unsafe-negation': 'off',
          'no-unsafe-optional-chaining': 'off',
          'no-unused-labels': 'off',
          'no-unused-vars': 'off',
          'no-useless-catch': 'off',
          'no-with': 'off',
          'require-yield': 'off',
          'use-isnan': 'off',
          'valid-typeof': 'off',
          'prefer-const': 'off',
        },
      }),
    ),
    name('#disable/typescript-eslint/strict-type-checked')(
      ts({
        rules: {
          '@typescript-eslint/restrict-template-expressions': [
            'error',
            {allowNumber: true, allowBoolean: true, allowRegExp: true},
          ],

          // TypeScript (tsc)
          '@typescript-eslint/no-unsafe-argument': 'off',
          '@typescript-eslint/no-use-before-define': 'off',

          // Biome.js
          '@typescript-eslint/no-explicit-any': 'off',
          '@typescript-eslint/no-extra-non-null-assertion': 'off',
          '@typescript-eslint/no-extraneous-class': 'off',
          '@typescript-eslint/no-invalid-void-type': 'off',
          '@typescript-eslint/no-misused-new': 'off',
          '@typescript-eslint/no-namespace': 'off',
          '@typescript-eslint/no-non-null-assertion': 'off',
          '@typescript-eslint/no-this-alias': 'off',
          '@typescript-eslint/no-unnecessary-type-constraint': 'off',
          '@typescript-eslint/no-unsafe-declaration-merging': 'off',
          '@typescript-eslint/no-useless-constructor': 'off',
          '@typescript-eslint/no-useless-empty-export': 'off',
          '@typescript-eslint/no-useless-template-literals': 'off',
          '@typescript-eslint/prefer-as-const': 'off',
          '@typescript-eslint/prefer-literal-enum-member': 'off',
        },
      }),
    ),
    name('#disable/typescript-eslint/stylistic-type-checked')(
      ts({
        rules: {
          // TypeScript (tsc)
          '@typescript-eslint/no-unused-vars': 'off',
          // Biome.js
          '@typescript-eslint/array-type': 'off',
          'dot-notation': 'off',
          '@typescript-eslint/dot-notation': 'off',
          '@typescript-eslint/no-confusing-non-null-assertion': 'off',
          '@typescript-eslint/no-empty-function': 'off',
          '@typescript-eslint/no-empty-interface': 'off',
          '@typescript-eslint/no-inferrable-types': 'off',
          '@typescript-eslint/prefer-for-of': 'off',
          '@typescript-eslint/prefer-function-type': 'off',
          '@typescript-eslint/prefer-namespace-keyword': 'off',
          '@typescript-eslint/prefer-optional-chain': 'off',
          // Not applicable
          '@typescript-eslint/ban-tslint-comment': 'off', // No TSLint
          '@typescript-eslint/consistent-type-assertions': 'off', // Only `as` assertions are written
        },
      }),
    ),
    name('#disable/typescript-eslint/too-inconvenient')(
      ts({rules: {'@typescript-eslint/no-confusing-void-expression': 'off'}}),
    ),
    name('#disable/react/recommended')(
      ts({rules: {'react/prop-types': 'off', 'react/jsx-no-undef': 'off', 'react/jsx-key': 'off'}}),
    ),
    name('#kodogu/dependency-injection')(ts({rules: importsOfProviderFiles})),
    name('#kodogu/dependency-injection/query-client-provider')(
      ts({
        ignores: testsAndStories,
        rules: {'no-restricted-imports': ['error', {paths: [reactContext, queryClientProvider]}]},
      }),
    ),
  ]);
}
