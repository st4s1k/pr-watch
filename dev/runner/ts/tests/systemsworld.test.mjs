// What the three systems' check does while a run goes (runner/ts/systemsworld.mjs, watchRun and afterRun), through a fake
// gh call: a failed job's log is saved the moment its job ends, while another system's job still runs, and queue.log
// names its first error. No test pushes or runs gh.
//   node --no-warnings --test runner/ts/tests/systemsworld.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterRun, watchRun } from '../systemsworld.mjs'

const LOG = [
  '2026-11-07T18:43:01.1234567Z ##[group]Run cargo clippy',
  '2026-11-07T18:43:09.1234567Z error: method `options` is never used',
  '2026-11-07T18:43:09.1234567Z   --> crates/core/src/notify.rs:27:5',
  '2026-11-07T18:43:10.1234567Z ##[error]Process completed with exit code 101.',
].join('\n')

// A log file in a temp folder that goes away with the test
function logIn(t) {
  const dir = mkdtempSync(join(tmpdir(), 'sw-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  return join(dir, 'systems.log')
}

const job = (name, status, conclusion, databaseId, steps = []) => ({ name, status, conclusion, databaseId, steps })
const failed = [{ name: 'Clippy', conclusion: 'failure' }]

// A fake gh: look n shows looks[n] (the last one stays); every call it got is kept, with the look it came in
function fake(looks) {
  const calls = []
  let look = -1
  const call = (seconds, ...args) => {
    calls.push(args.join(' '))
    if (args[0] === 'run' && args[1] === 'view') return { status: 0, stdout: JSON.stringify({ jobs: looks[Math.min(++look, looks.length - 1)] }) }
    if (args[0] === 'api') return { status: 0, stdout: LOG }
    return { status: 0, stdout: '' }
  }
  return { call, calls }
}

test('linux is saved on the second look, before macos ends; the cancel comes last', (t) => {
  const log = logIn(t)
  const w = fake([
    [job('windows', 'queued', '', 9), job('linux', 'in_progress', '', 7), job('macos', 'in_progress', '', 8)],
    [job('windows', 'queued', '', 9), job('linux', 'completed', 'failure', 7, failed), job('macos', 'in_progress', '', 8)],
    [job('windows', 'queued', '', 9), job('linux', 'completed', 'failure', 7, failed), job('macos', 'completed', 'failure', 8, [{ name: 'Test', conclusion: 'failure' }])],
  ])
  let clock = 0                                     // a clock that only the pauses move
  const said = []
  const answer = watchRun(w.call, log, '41', (s, t) => said.push(`${s}: ${t}`), 100, 30, () => { clock += 30000 }, () => clock)
  afterRun(w.call, '41', answer)
  assert.deepEqual(answer, { windows: '', linux: 'failure', macos: 'failure' })
  const view = (n) => w.calls.filter((c) => c.startsWith('run view'))[n]
  assert.ok(view(1) && w.calls.indexOf('api repos/st4s1k/pr-watch/actions/jobs/7/logs --allow-escape-sequences') === 2)
  assert.equal(w.calls.filter((c) => c.startsWith('api')).length, 2)
  assert.equal(said[0], 'linux: Clippy: method `options` is never used, crates/core/src/notify.rs:27')
  assert.equal(said.length, 2)
  assert.equal(w.calls.at(-1), 'run cancel 41 --repo st4s1k/pr-watch')
  const text = readFileSync(log, 'utf8')
  assert.ok(text.indexOf('== linux ==') < text.indexOf('== macos =='))
  assert.equal(text.split('error: method').length, 3)
})

test('a log that cannot be fetched is a word, and the check goes on', (t) => {
  const log = logIn(t)
  const call = (s, ...args) => (args[0] === 'api' ? { status: 1, stdout: '' } : { status: 0, stdout: JSON.stringify({ jobs: ['windows', 'linux', 'macos'].map((n, i) => job(n, 'completed', n === 'linux' ? 'failure' : 'success', i)) }) })
  const said = []
  const answer = watchRun(call, log, '41', (s, t) => said.push(`${s}: ${t}`), 0, 30, () => {})
  assert.equal(answer.macos, 'success')
  assert.deepEqual(said, ['linux: no log for linux'])
})

test('three green jobs read no log and cancel nothing', (t) => {
  const w = fake([['windows', 'linux', 'macos'].map((n, i) => job(n, 'completed', 'success', i))])
  const log = logIn(t)
  const answer = afterRun(w.call, '41', watchRun(w.call, log, '41', () => {}, 100, 30, () => {}))
  assert.deepEqual(answer, { windows: 'success', linux: 'success', macos: 'success' })
  assert.equal(w.calls.length, 1)
})

test('no error line: the ##[error] line', (t) => {
  const log = logIn(t)
  const call = (s, ...args) => (args[0] === 'api' ? { status: 0, stdout: '2026-11-07T18:43:10.1Z ##[error]Process completed with exit code 1.' } : { status: 0, stdout: JSON.stringify({ jobs: [job('linux', 'completed', 'failure', 7, [{ name: 'Test', conclusion: 'failure' }])] }) })
  const said = []
  watchRun(call, log, '41', (s, t) => said.push(t), 0, 30, () => {})
  assert.deepEqual(said, ['Test: Process completed with exit code 1.'])
})
