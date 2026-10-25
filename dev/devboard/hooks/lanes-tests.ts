// The tests runner's lane (the maintainer, 2026-10-21: "I basically want to take the tests from the bug runner queue and
// put them in a separate runner to run in parallel, and not pile up"; the mockup agreed, yes): its In flight card over
// its queue, under the Tests heading. It is the bug runner's card in every way (the maintainer, 2026-10-22: the Mac's
// load never holds it, so no "waiting: load" line). Pure, no $.
import type { LaneDef, LaneState } from './lanes.ts'
import { readWaiter } from './lanes-waiter.ts'
import type { BoardData } from './model.ts'
import { kindWords } from './reader/testsjob.ts'
import { NOTHING } from './runnerwait.ts'
import { BUILD_STAGES } from './stages.ts'
import { testEdge } from './working.ts'

// The fix runner's card, and while the tests job runs its run under it (the maintainer, 2026-10-25: "Say the test run"):
// "Testing v1.72.3 · 10 of ~38 min", the bar for a full suite, "No fix builds meanwhile."; its lone "running" and
// "Nothing builds or ships now." go
function read(d: BoardData): LaneState | null {
  const s = readWaiter(d, d.testfix, 'testfix', 'test')
  const j = d.tests_job
  if (!s || j?.state !== 'running' || d.lane_pauses?.tests) return s
  const took = j.minutes != null ? ' · ' + j.minutes + (j.expected ? ' of ~' + j.expected + ' min' : ' min') : ''
  const run = { key: 'run', segs: [{ t: 'Testing ' + j.tag + took + ' (' + kindWords(j) + ')', c: 'inactive' as const }],
    ...(j.kind === 'changed' ? {} : { bar: j.fraction || 0 }) }
  const meanwhile = { key: 'meanwhile', segs: [{ t: 'No fix builds meanwhile.', c: 'inactive' as const }] }
  const idle = s.flight ? s.idle : (s.idle || []).filter((x) => x !== NOTHING)
  return { ...s, word: s.flight || s.word !== 'running' ? s.word : '', idle, foot: [...(s.foot || []), run, meanwhile] }
}

export const TESTS_LANE: LaneDef = {
  title: 'In flight', keys: { card: 'test-flight', short: 'tsf', stage: 'test-', journey: 'journey-tests' }, stages: BUILD_STAGES,
  noun: 'test', read, edge: testEdge, pause: 'testfix',
  watch: { toggle: 'watchTests', lane: 'testfix' },
  queue: { list: 'testfix', title: 'Queue', empty: 'No failing tests queued.' }, done: { list: 'testfixDone', lane: 'testfix' },
  parked: { list: 'testfixParked', lane: 'testfix' },
}
