// /progress outside the board (run-queue.sh progress, for the progress skill): its arguments go to the board's own read,
// devboard/progress.mjs, and its exit status comes back; a typo says how and reads nothing. The read itself:
// devboard/tests/reader-*.test.ts. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

test('a typo or --help goes to progress.mjs, which says how and reads nothing; its exit status is the tool\'s', () => {
  for (const args of [['--help'], ['--peak'], ['stray']]) {
    const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'progress', ...args], { encoding: 'utf8' })
    assert.deepEqual([r.status, r.stdout], [2, ''], args.join(' '))
    assert.match(r.stderr, /^usage: node progress\.mjs \[--since ISO\|--all\] \[--peek\] \[--json\]/)
  }
})
