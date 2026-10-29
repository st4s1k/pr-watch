// The feature runner held by the Bugs-first rule says "waits for Bugs (N)" in the heading, NOW, IN FLIGHT and the queue,
// never an old gate pause (the maintainer, 2026-10-27: after Resume the board still said "Paused by the usage gate")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { withHeld } from '../hooks/lists.ts'
import { paused } from '../hooks/reader/lanes.ts'
import { GATED, RUNNING } from './fixtures.ts'

const held: typeof RUNNING = { ...RUNNING, flight: null, runner: { ...RUNNING.runner, bugs_wait: 28 } }
test('a gate pause ends at the lane\'s later resume, gate open, or Bugs wait line', () => {
  const pause = '2026-10-27 14:26 paused by the usage gate; looking again about 14:56, or as soon as the gate changes'
  expect(paused([pause])).not.toBeNull()
  for (const end of ['resume pressed', 'gate open: going on', 'waits: 28 bugs queued', 'gate changed: going on']) {
    expect(paused([pause, '2026-10-27 15:22 ' + end])).toBeNull()
  }
})
