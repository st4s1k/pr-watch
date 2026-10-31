// /progress outside the board (run-queue.sh progress, for the progress skill): its arguments go to the board's own read,
// devboard/progress.mjs, and its exit status comes back; a typo says how and reads nothing. The read itself:
// devboard/tests/reader-*.test.ts. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

test('a typo goes to progress.mjs, which says how and reads nothing; its exit status is the tool\'s', () => {
  for (const args of [['--peak'], ['stray']]) {
    const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'progress', ...args], { encoding: 'utf8' })
    assert.deepEqual([r.status, r.stdout], [2, ''], args.join(' '))
    assert.match(r.stderr, /^usage: node progress\.mjs \[--since ISO\|--all\] \[--peek\] \[--json\]/)
  }
})

const run = (...args) => spawnSync(process.execPath, ['--no-warnings', CLI, 'progress', ...args], { encoding: 'utf8' })

test('--json carries what the board window draws: the runners\' sessions and the usage series', () => {
  const r = run('--peek', '--json')
  assert.equal(r.status, 0, r.stderr)
  const read = JSON.parse(r.stdout)
  assert.ok(Array.isArray(read.sessions.runner))
  assert.ok(!('cleanup' in read.sessions) && !('log' in read), 'Sessions\' rest and the Log are the window\'s own')
  if (read.usage) assert.ok(read.usage.series.points.length > 0, 'the week hour by hour, for the window\'s chart')
})

test('--suite TAG prints that release\'s suite log as JSON, for the window\'s Log', () => {
  const r = run('--suite', 'v0.0.0')
  assert.equal(r.status, 0, r.stderr)
  const log = JSON.parse(r.stdout)
  assert.equal(log.tag, 'v0.0.0')
  assert.ok(Array.isArray(log.failed) && Array.isArray(log.log))
})
