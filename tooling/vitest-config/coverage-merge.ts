import {spawnSync} from 'node:child_process';
import {rmSync} from 'node:fs';
import path from 'node:path';

// Runs `test:coverage:blob` in every frontend package and merges their blob reports into `coverage/` at the root of the
// repository. Written in TypeScript so that the task runs in the shell that mise picks on every operating system.
//
// A blob report holds the results without printing them, so the merge is the step that shows which test failed: it
// runs after a failing package as well, and the task fails when either step does.

const root = path.resolve(import.meta.dirname, '..', '..');
const reports = path.join(root, '.vitest-reports');

function run(command: string, args: readonly string[]): number {
  return spawnSync(command, args, {cwd: root, stdio: 'inherit'}).status ?? 1;
}

rmSync(reports, {recursive: true, force: true});
// Every package runs, so that the merged report has the results of the packages after a failing one as well.
const tests = run('mise', ['run', '--continue-on-error', '--tag', 'frontend', '//...:test:coverage:blob']);
const merge = run(process.execPath, ['x', '--no-install', 'vitest', 'run', `--merge-reports=${reports}`, '--coverage']);
process.exitCode = tests === 0 ? merge : tests;
