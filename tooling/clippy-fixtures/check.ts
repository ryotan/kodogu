import {spawnSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import path from 'node:path';

// Lints the crate of `apps/desktop/clippy-fixtures` with Clippy and compares what Clippy reports with its
// `expected.txt`, one line for each diagnostic. Usage: bun check.ts. Exits with 1 when they differ.
//
// So that a method removed from `clippy.toml`, or a rule that stops matching its method, fails the lint task: nothing
// else calls these methods outside the places that allow them. The exit status of Cargo is not compared: with
// `--message-format=json` it is 0 even when warnings are denied.

const here = import.meta.dirname;
const repository = path.resolve(here, '..', '..');
const crate = 'kodogu-clippy-fixtures';
const fixtures = path.join(repository, 'apps', 'desktop', 'clippy-fixtures');

type Span = {
  readonly file_name: string;
  readonly line_start: number;
  readonly column_start: number;
  readonly is_primary: boolean;
};
type CargoMessage = {
  readonly reason: string;
  readonly message?: {
    readonly level: string;
    readonly message: string;
    readonly code: {readonly code: string} | null;
    readonly spans: readonly Span[];
  };
};

function diagnostic(line: string): string[] {
  const {reason, message} = JSON.parse(line) as CargoMessage;
  const span = message?.spans.find(candidate => candidate.is_primary);
  if (reason !== 'compiler-message' || message === undefined || span === undefined) {
    return [];
  }
  const file = span.file_name.split(path.sep).join('/');
  const code = message.code?.code ?? '(no code)';
  return [`${file}:${span.line_start}:${span.column_start} ${message.level} ${code} ${message.message}`];
}

function main(): number {
  // The flags of the lint of the workspace, so that the dependencies it checked are reused where the features agree.
  const result = spawnSync(
    'cargo',
    ['clippy', '--locked', '--no-deps', '--all-features', '--release', '--package', crate, '--message-format=json'],
    {cwd: repository, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024},
  );
  if (result.error) {
    throw result.error;
  }
  const lines = result.stdout.split('\n').filter(line => line.startsWith('{'));
  const actual = `${lines.flatMap(diagnostic).sort().join('\n')}\n`;
  const expected = readFileSync(path.join(fixtures, 'expected.txt'), 'utf8').replace(/\r\n/g, '\n');
  if (actual === expected) {
    console.log(`ok ${crate}`);
    return 0;
  }
  console.log(`FAIL ${crate}\n--- expected\n${expected}--- actual\n${actual}\n${result.stderr}`);
  return 1;
}

process.exitCode = main();
