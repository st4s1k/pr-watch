// The three systems' check before a push (runner/ts/systems.ts) on a made-up world: a commit that touches no rust/ file
// starts no run; one that does is green only when windows, linux and macos all say success.
//   node --no-warnings --test runner/ts/tests/systems.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { systemsCheck } from '../systems.ts'

const SHA = 'abcdef1234567'
const ALL = { windows: 'success', linux: 'success', macos: 'success' }

function world(files, answer = ALL) {
  const w = {
    ran: [], said: [],
    changed: () => files,
    systemsLog: (sha) => `/t/sessions/systems-${sha.slice(0, 7)}.log`,
    systems: (sha, log) => {
      w.ran.push([sha, log])
      return answer
    },
    say: (line) => w.said.push(line),
  }
  return w
}

test('no rust/ file changed: no run is started', () => {
  const w = world(['bin/x.py'])
  assert.deepEqual(systemsCheck(w, SHA), { bad: [], quiet: [], log: '' })
  assert.deepEqual(w.ran, [])
})

test('all three succeed: nothing bad, the green line', () => {
  const w = world(['rust/src/main.rs'])
  assert.deepEqual(systemsCheck(w, SHA), { bad: [], quiet: [], log: '' })
  assert.deepEqual(w.ran, [[SHA, '/t/sessions/systems-abcdef1.log']])
  assert.deepEqual(w.said, ['  abcdef1 runs on the three systems', '  abcdef1 on windows, linux, macos: green'])
})

test('windows fails: it is named with the log', () => {
  const w = world(['rust/src/lib.rs'], { ...ALL, windows: 'failure' })
  assert.deepEqual(systemsCheck(w, SHA), { bad: ['windows'], quiet: [], log: '/t/sessions/systems-abcdef1.log' })
  assert.deepEqual(w.said.slice(1), ['  abcdef1 fails on windows'])
})

test('linux did not answer: it is quiet, not bad', () => {
  const w = world(['rust/Cargo.toml'], { ...ALL, linux: '' })
  assert.deepEqual(systemsCheck(w, SHA), { bad: [], quiet: ['linux'], log: '/t/sessions/systems-abcdef1.log' })
  assert.deepEqual(w.said.slice(1), ['  abcdef1: no answer from linux (see the log)'])
})

test('a system the run left out counts as no answer', () => {
  const w = world(['rust/Cargo.toml'], { windows: 'success', macos: 'success' })
  assert.deepEqual(systemsCheck(w, SHA).quiet, ['linux'])
})

test('a cancelled job did not answer: quiet, not bad', () => {
  const w = world(['rust/Cargo.toml'], { ...ALL, windows: 'cancelled' })
  const found = systemsCheck(w, SHA)
  assert.deepEqual([found.bad, found.quiet], [[], ['windows']])
})
