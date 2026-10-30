// run-queue.sh progress [--since ISO|--all] [--peek] [--json] [--kept] [--suite TAG] [--tests-job PATH] [--log PATH] [--gate PATH]:
// /progress outside the dev board, for the progress skill (it lives in pr-watch's .claude/skills/progress and calls
// this). The read is the board's own (devboard/hooks/reader/): devboard/progress.mjs runs it in a node of its own with
// these arguments and prints the same lines (or with --json what the board draws); its exit status is this one's.
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--since ISO|--all] [--peek] [--json] [--kept] [--suite TAG] [--tests-job PATH] [--log PATH] [--gate PATH]',
  help: '/progress outside the dev board, for the progress skill: the same read as the board (devboard/progress.mjs) in plain lines;\n' +
    '--json: what the board window draws; --kept: the window\'s read, no git fetch and no usage call; --suite TAG: the tests job\'s log of that release, as JSON.',
}

export function main(args) {
  const ran = spawnSync(process.execPath, ['--no-warnings', join(folders().t, 'devboard', 'progress.mjs'), ...args],
    { stdio: 'inherit' })
  return ran.status ?? 1
}
