import {existsSync} from 'node:fs';
import {createRequire} from 'node:module';
import path from 'node:path';

import {ESLint} from 'eslint';

// Lints a table of code with the configuration of `index.ts` and compares what the rules of the dependency injection
// report with what each row expects. Usage: bun check.ts. Exits with 1 when a row differs.
//
// So that a rule that stops matching, or a configuration that stops applying to a kind of file, fails the lint task:
// no file of the repository breaks these rules. The code is linted as if it were at the row's path, so the
// configurations for tests and stories apply or not as they would there, and no file with a violation is on disk.

const repository = path.resolve(import.meta.dirname, '..', '..');
// The rules that the rows check, and a parsing error, which ESLint reports without a rule and which fails every row.
const rules = ['no-restricted-imports'] as const;
type Rule = (typeof rules)[number] | 'parsing';

// A message of a checked rule, where ESLint reports it.
type Report = {readonly rule: Rule; readonly line: number; readonly column: number};
const at = (rule: Rule, line: number, column: number): Report => ({rule, line, column});
const format = ({rule, line, column}: Report) => `${rule}:${line}:${column}`;

// The packages whose `eslint.config.mjs` the rows use.
type Package = 'apps/desktop/foundation' | 'apps/desktop/injection' | 'apps/desktop/routing';

type Row = {
  readonly name: string;
  readonly package: Package;
  // The file's path inside the package, as if the code were there.
  readonly file: string;
  readonly code: string;
  // In the order of the code.
  readonly expected: readonly Report[];
};

const options = "const options = {queryKey: ['checked'], queryFn: () => 1};";

// Each case of a hook or a component, with what is reported when it is in a file of the application. A case that
// renders a Provider is reported only there: tests and stories may render a query client of their own.
type Case = {
  readonly name: string;
  readonly code: string;
  readonly expected: readonly Report[];
  readonly rendersAProvider?: true;
};
const cases: readonly Case[] = [
  {
    name: '`useContext` from react',
    code: "import {useContext} from 'react';\nexport const useChecked = useContext;",
    expected: [at('no-restricted-imports', 1, 9)],
  },
  {
    name: '`useContext` through the default import of react',
    code: "import React from 'react';\nexport const useChecked = () => React.useContext(React.createContext(1));",
    expected: [at('no-restricted-imports', 1, 8)],
  },
  {
    name: '`useContext` through a namespace import of react',
    code: "import * as React from 'react';\nexport const useChecked = () => React.useContext(React.createContext(1));",
    expected: [at('no-restricted-imports', 1, 8)],
  },
  {
    name: '`use` from react',
    code: "import {use} from 'react';\nexport const useChecked = use;",
    expected: [at('no-restricted-imports', 1, 9)],
  },
  {
    name: '`QueryClientProvider`',
    code: "import {QueryClientProvider} from '@tanstack/react-query';\nexport const Checked = QueryClientProvider;",
    expected: [at('no-restricted-imports', 1, 9)],
    rendersAProvider: true,
  },
  {
    name: 'a namespace import of TanStack Query, which includes `QueryClientProvider`',
    code: `import * as Query from '@tanstack/react-query';\n${options}\nexport const useChecked = () => Query.useQuery(options);`,
    expected: [at('no-restricted-imports', 1, 8)],
    rendersAProvider: true,
  },
  {
    name: 'hooks of TanStack Query with the client of the Provider that the router renders',
    code: `import {useQuery, useQueryClient} from '@tanstack/react-query';\n${options}\nexport function useChecked() {\n  useQueryClient();\n  return useQuery(options);\n}`,
    expected: [],
  },
];

// A case as a row of a file of the foundation.
const inFoundation =
  (file: string, where: string, inTestsOrStories: boolean) =>
  ({name, code, expected, rendersAProvider}: Case): Row => ({
    name: `${name}, ${where}`,
    package: 'apps/desktop/foundation',
    file,
    code,
    expected: inTestsOrStories && rendersAProvider ? [] : expected,
  });

const rows: readonly Row[] = [
  ...cases.map(inFoundation('src/hooks/useChecked.tsx', 'in a hook file', false)),
  ...cases.map(inFoundation('src/hooks/useChecked.spec.tsx', 'in a test', true)),
  ...cases.map(inFoundation('src/hooks/Checked.story.tsx', 'in a story', true)),
  {
    name: '`useContext` in the one file of the injection package that reads a context',
    package: 'apps/desktop/injection',
    file: 'src/definePackageContext.tsx',
    code: "import {useContext} from 'react';\nexport const useChecked = useContext;",
    expected: [],
  },
  {
    name: '`QueryClientProvider` in the router, which renders the one of the window',
    package: 'apps/desktop/routing',
    file: 'src/router.ts',
    code: "import {QueryClientProvider} from '@tanstack/react-query';\nexport const Checked = QueryClientProvider;",
    expected: [],
  },
  {
    name: '`useContext` in the router',
    package: 'apps/desktop/routing',
    file: 'src/router.ts',
    code: "import {useContext} from 'react';\nexport const useChecked = useContext;",
    expected: [at('no-restricted-imports', 1, 9)],
  },
];

// One ESLint for each package, with its own configuration. A file that is not on disk is in no project of
// TypeScript, so it is type-checked in a project of its own with the package's compiler options.
async function linterOf(packageDirectory: string, files: readonly string[]): Promise<ESLint> {
  const {default: config} = (await import(path.join(packageDirectory, 'eslint.config.mjs'))) as {
    default: ESLint.Options['overrideConfig'];
  };
  const virtual = files.filter(file => !existsSync(path.join(packageDirectory, file)));
  // `detect` looks for React from the working directory, which is not the package's.
  const react = createRequire(path.join(packageDirectory, 'package.json'))('react/package.json') as {version: string};
  return new ESLint({
    cwd: packageDirectory,
    overrideConfigFile: true,
    overrideConfig: [
      ...[config ?? []].flat(),
      {
        files: ['**/*.ts', '**/*.tsx'],
        settings: {react: {version: react.version}},
        languageOptions: {
          parserOptions: {projectService: {allowDefaultProject: virtual, defaultProject: 'tsconfig.json'}},
        },
      },
    ],
  });
}

function reportOf(ruleId: string | null): Rule | undefined {
  if (ruleId === null) {
    return 'parsing';
  }
  return rules.find(rule => rule === ruleId);
}

async function actual(linter: ESLint, row: Row): Promise<Report[]> {
  const [result] = await linter.lintText(row.code, {filePath: path.join(repository, row.package, row.file)});
  return (result?.messages ?? []).flatMap(message => {
    const rule = reportOf(message.ruleId);
    return rule === undefined ? [] : [at(rule, message.line, message.column)];
  });
}

async function lintersOfRows(): Promise<ReadonlyMap<Package, ESLint>> {
  const packages = [...new Set(rows.map(row => row.package))];
  const files = (name: Package) => [...new Set(rows.filter(row => row.package === name).map(row => row.file))];
  const entries = packages.map(async name => [name, await linterOf(path.join(repository, name), files(name))] as const);
  return new Map(await Promise.all(entries));
}

// Whether the row's code is reported as the row expects; prints the row when not.
async function passes(linters: ReadonlyMap<Package, ESLint>, row: Row): Promise<boolean> {
  const linter = linters.get(row.package);
  if (linter === undefined) {
    throw new Error(`No linter for ${row.package}`);
  }
  const expected = row.expected.map(format);
  const found = (await actual(linter, row)).map(format);
  if (found.join('\n') === expected.join('\n')) {
    return true;
  }
  console.log(`FAIL ${row.name}\n  expected: ${expected.join(', ')}\n  actual:   ${found.join(', ')}`);
  return false;
}

async function main(): Promise<number> {
  const linters = await lintersOfRows();
  const results = [];
  for (const row of rows) {
    results.push(await passes(linters, row));
  }
  const failed = results.filter(passed => !passed).length;
  console.log(failed === 0 ? `ok ${rows.length} rows` : `${failed} of ${rows.length} rows differ`);
  return failed === 0 ? 0 : 1;
}

process.exitCode = await main();
