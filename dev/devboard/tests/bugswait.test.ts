// The feature runner held by the Bugs-first rule says "waits for Bugs (N)" in the heading, NOW, IN FLIGHT and the queue,
// never an old gate pause (the maintainer, 2026-10-27: after Resume the board still said "Paused by the usage gate")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { headWords, GROUPS } from '../hooks/lanegroups.ts'
import { withHeld } from '../hooks/lists.ts'
import { runnerRows } from '../hooks/runnerrows.ts'
import { buildWait } from '../hooks/runnerwait.ts'
import { paused } from '../hooks/reader/lanes.ts'
import { GATED, RUNNING } from './fixtures.ts'

const held: typeof RUNNING = { ...RUNNING, flight: null, runner: { ...RUNNING.runner, bugs_wait: 28 } }
const text = (d: typeof RUNNING) => buildWait(d).map((s) => s.segs.map((x) => ('t' in x ? x.t : '')).join(''))

test('the four places say the same words while the Bugs-first rule holds the runner', () => {
  expect(runnerRows(held)[0]!.word).toBe('waits for Bugs (28)')
  expect(text(held)[0]).toBe('Waits for Bugs (28)')
  expect(headWords(GROUPS[0]!, held).map((s) => ('t' in s ? s.t : '')).join('')).toContain('waits for Bugs (28)')
  expect(withHeld({ queue: [], bugs: [], testfix: [], tools: [], rust: [] }, held).queue[0]?.words).toBe('waits for Bugs (28)')
})

test('a gate pause still in force shows the pause, not the Bugs wait', () => {
  const gated = { ...GATED, flight: null, runner: { ...GATED.runner, bugs_wait: 28 } }
  expect(runnerRows(gated)[0]!.word).toBe('paused')
  expect(text(gated)[0]).toBe('Paused by the usage gate')
})

test('a gate pause ends at the lane\'s later resume, gate open, or Bugs wait line', () => {
  const pause = '2026-10-27 14:26 paused by the usage gate; looking again about 14:56, or as soon as the gate changes'
  expect(paused([pause])).not.toBeNull()
  for (const end of ['resume pressed', 'gate open: going on', 'waits: 28 bugs queued', 'gate changed: going on']) {
    expect(paused([pause, '2026-10-27 15:22 ' + end])).toBeNull()
  }
})
