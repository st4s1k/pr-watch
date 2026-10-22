// The tests runner's lane (the maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and
// put them in a separate runner to run in parallel, and not pile up"; the mockup agreed, yes): its In flight card, "Tests
// in flight", over its queue "Tests". It is the bug runner's card in every way but its words, and one more line: while it
// waits for the Mac to be less busy (the load average over its limit, runner/ts/loadwait.ts) it says "waiting: load 31".
// Pure, no $.
import type { BoardData } from './model.ts'
import type { LaneDef, Said } from './lanes.ts'
import { readWaiter } from './lanes-waiter.ts'
import { BUILD_STAGES } from './stages.ts'
import { testEdge } from './working.ts'

const LOAD = 20                                          // the limit when none is set (runner/settings.py's default)
const WAITING = /^\d\d:\d\d waiting: load (\d+)$/               // the runner's last line while the load holds it

// "Waiting: load 31 · starts under 20": its last line says the load, the settings say the limit
function loadSaid(d: BoardData): Said[] {
  const r = d.testfix?.runner
  const at = r && r.state === 'running' ? WAITING.exec(r.last ?? '') : null
  const limit = d.settings?.testfix?.load ?? LOAD
  return at ? [{ key: 'load', segs: [{ t: 'Waiting: load ' + at[1], c: 'warning' }, { t: ' · starts under ' + limit, c: 'inactive' }] }] : []
}

export const TESTS_LANE: LaneDef = {
  title: 'Tests in flight', keys: { card: 'test-flight', short: 'tsf', stage: 'test-', journey: 'journey-tests' }, stages: BUILD_STAGES,
  noun: 'test', read: (d) => readWaiter(d, d.testfix, 'testfix', 'test', loadSaid(d)), edge: testEdge, pause: 'testfix',
  watch: { toggle: 'watchTests', lane: 'testfix' },
  queue: { list: 'testfix', title: 'Tests', empty: 'No failing tests queued.' },
}
