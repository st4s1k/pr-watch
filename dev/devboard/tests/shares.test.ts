// Each runner's own use of the week in the NOW card, in % as the Usage card counts it (≈ only for an estimate), the
// others' after them, then the watchdog; each In flight card's build alone in the same %; and how each card finds its
// build's own cost.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Flight } from '../hooks/model.ts'
import { ownCosts } from '../hooks/reader/owncost.ts'
import { BUGS_BUILDING, RUNNING, SHIPPING, TOOLS_HELD, TOOLS_RUNNER, WITH_SHARES } from './fixtures.ts'
const LIVE: BoardData = { ...WITH_SHARES, usage: { ...WITH_SHARES.usage!, estimated: false } }
const WATCHDOG = '● watchdog on · doctors 1 of 3 in 12 h'
const RUNNERS = ['● runner running ≈ 31 %', '● bug runner building ≈ 9 %', '● tools runner building ≈ 4 %', 'others ≈ 6 %', WATCHDOG]
test('each card finds its own build: the running one by its session, a built one by its commit, else its title', () => {
  const answered = [{ lane: 'runner' as const, result: 'READY 83201e2aaaa Another title', units: 4 },
    { lane: 'bugs' as const, result: 'READY 9999999 Bug number 1.', units: 0.9 },
    { lane: 'runner' as const, result: "READY 1111111 The tests never show a notification on the Mac's screen", units: 7 }]
  const builds = [{ units: 2, size: 'S', kind: 'bug' }, { units: 4, size: 'S', kind: 'bug' }, { units: 9, size: 'M', kind: 'feature' }]
  const d: BoardData = structuredClone({ ...SHIPPING, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER,
    sessions: { runner: [{ label: 'build', pid: '1', minutes: 3, cost: 0.4, lane: 'tools' }], other: [] } })
  ownCosts(d, answered, builds)
  expect([d.flight, d.bugs?.flight, d.tools?.flight].map((f) => [f?.units, f?.usual])).toEqual([[4, 3], [0.9, 3], [0.4, 9]])
  const running: BoardData = structuredClone({ ...RUNNING, building: { item: 'x', minutes: 3, seconds: 0, note: '', label: 'build', cost: 1.7 } })
  ownCosts(running, answered, [])
  expect([running.flight?.units, running.flight?.usual]).toEqual([1.7, null])
  const unknown: BoardData = structuredClone({ ...SHIPPING, flight: { ...SHIPPING.flight!, commit: '5555555', item: 'Gone' } as Flight })
  ownCosts(unknown, answered, [])
  expect(unknown.flight?.units).toBeNull()                                        // no build of its own found
  const checked: BoardData = structuredClone({ ...RUNNING, tools: TOOLS_HELD })   // no commit, its session's own title
  ownCosts(checked, [{ lane: 'tools', result: 'READY 1111111 An older tools item', units: 2 },
    { lane: 'tools', result: 'READY 2222222 Tools card and Tools in flight', units: 3 }], [])
  expect(checked.tools?.flight?.units).toBe(3)                                    // the tools runner's newest READY
  const byHand: BoardData = structuredClone({ ...RUNNING, tools: { ...TOOLS_HELD, flight: { ...TOOLS_HELD.flight!, by: 'hand' } } })
  ownCosts(byHand, [{ lane: 'tools', result: 'READY 1234567 Tools card and Tools in flight on the dev board', units: 3 }], [])
  expect(byHand.tools?.flight?.units).toBeUndefined()                             // built by hand: no session of its own
})
