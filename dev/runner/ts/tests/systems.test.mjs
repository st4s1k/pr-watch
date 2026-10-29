// The three systems' check of a commit (runner/ts/systems.ts, run on main's head by the daily run: systemsday.ts) on a
// made-up world: a commit that touches no rust/ file starts no run; one that does is green only when windows, linux
// and macos all say success; a system that fails and one that is silent are each said.
//   node --no-warnings --test runner/ts/tests/systems.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { shipStage, usuals } from '../../../devboard/hooks/reader/hang.ts'
import { redSystems } from '../../../devboard/hooks/reader/redsystems.ts'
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
  assert.deepEqual(w.said, ['systems abcdef1: runs on windows, linux, macos', 'systems abcdef1: windows, linux, macos green'])
})

test('windows fails: it is named with the log', () => {
  const w = world(['rust/src/lib.rs'], { ...ALL, windows: 'failure' })
  assert.deepEqual(systemsCheck(w, SHA), { bad: ['windows'], quiet: [], log: '/t/sessions/systems-abcdef1.log' })
  assert.deepEqual(w.said.slice(1), ['systems abcdef1: fails on windows'])
})

test('linux did not answer: it is quiet, not bad', () => {
  const w = world(['rust/Cargo.toml'], { ...ALL, linux: '' })
  assert.deepEqual(systemsCheck(w, SHA), { bad: [], quiet: ['linux'], log: '/t/sessions/systems-abcdef1.log' })
  assert.deepEqual(w.said.slice(1), ['systems abcdef1: no answer from linux (log /t/sessions/systems-abcdef1.log)'])
})

test('one fails and another is silent: each is said, so a silent machine is never hidden by a red one', () => {
  const w = world(['rust/Cargo.toml'], { ...ALL, windows: 'failure', linux: '' })
  assert.deepEqual(systemsCheck(w, SHA), { bad: ['windows'], quiet: ['linux'], log: '/t/sessions/systems-abcdef1.log' })
  assert.deepEqual(w.said.slice(1), ['systems abcdef1: fails on windows',
    'systems abcdef1: no answer from linux (log /t/sessions/systems-abcdef1.log)'])
})

test("its lines in a lane's log move no ship's stage (hang.ts reads two spaces and the sha for a ship's Check)", () => {
  for (const answer of [ALL, { ...ALL, windows: 'failure' }, { ...ALL, linux: '' }]) {
    const w = world(['rust/Cargo.toml'], answer)
    systemsCheck(w, SHA)
    const lines = w.said.map((line) => `2026-10-30 04:10 [rust] ${line}`)
    const stage = shipStage(lines, new Date(2026, 9, 30, 4, 0), usuals(lines))
    assert.deepEqual([stage?.stage, stage?.first], ['Check', true], lines.join('\n'))   // still the ship's own first Check
  }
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

test('the dev board reads a row from its "fails on" line for each system that fails, and none for one that is silent', () => {
  const w = world(['rust/Cargo.toml'], { windows: 'failure', linux: 'failure', macos: '' })
  systemsCheck(w, SHA)
  const log = w.said.map((line) => `2026-10-30 04:12 [rust] ${line}`)
  assert.deepEqual(redSystems(log, new Date(2026, 9, 30, 9, 0)).map((r) => [r.system, r.sha]), [['windows', 'abcdef1'], ['linux', 'abcdef1']])
})
