// /progress outside the board (run-queue.sh progress, for the progress skill): node hands its words to the Rust program
// (prw-dev run progress, runner/ts/rusttool.mjs); a typo says how and reads nothing. The lines themselves:
// board-window/tests/progress.rs. No node reads the board any more: the error watch is Rust's (board-window/src/errors/).
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { program } from './boardkit.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

test("a typo gives the Rust program's usage line and exit 2, with nothing read", () => {
  program()
  for (const args of [['--peak'], ['stray']]) {
    const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'progress', ...args], { encoding: 'utf8' })
    assert.deepEqual([r.status, r.stdout], [2, ''], args.join(' '))
    assert.match(r.stderr, /^usage: run-queue\.sh progress \[--since ISO\|--all\] \[--peek\] \[--json\] \[--tests-job PATH\] \[--log PATH\] \[--gate PATH\]/)
  }
})
