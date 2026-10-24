// The tests runner's lane (the maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and
// put them in a separate runner to run in parallel, and not pile up"; the mockup agreed, yes): its In flight card over
// its queue, under the Tests heading. It is the bug runner's card in every way (the maintainer, 2026-10-22: the Mac's
// load never holds it, so no "waiting: load" line). Pure, no $.
import type { LaneDef } from './lanes.ts'
import { readWaiter } from './lanes-waiter.ts'
import { BUILD_STAGES } from './stages.ts'
import { testEdge } from './working.ts'

export const TESTS_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'test-flight', short: 'tsf', stage: 'test-', journey: 'journey-tests' }, stages: BUILD_STAGES,
  noun: 'test', read: (d) => readWaiter(d, d.testfix, 'testfix', 'test'), edge: testEdge, pause: 'testfix',
  watch: { toggle: 'watchTests', lane: 'testfix' },
  queue: { list: 'testfix', title: 'Queue', empty: 'No failing tests queued.' }, done: { list: 'testfixDone', lane: 'testfix' },
  parked: { list: 'testfixParked', lane: 'testfix' },
}
