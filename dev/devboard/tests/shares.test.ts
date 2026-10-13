// Each runner's own use of the week on the states line, in % as the Usage card counts it (≈ only for an estimate), the
// others' after them, the watchdog on a line of its own where they do not fit; each In flight card's build alone in the
// same %; and how each card finds its build's own cost.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Flight } from '../hooks/model.ts'
import { ownCosts } from '../hooks/reader/owncost.ts'
import { weekShare } from '../hooks/weekshare.ts'
import { BUGS_BUILDING, RUNNING, SHIPPING, TOOLS_HELD, TOOLS_RUNNER, WITH_SHARES } from './fixtures.ts'
import { board, find, fits, must, runs, said } from './kit.tsx'

const LIVE: BoardData = { ...WITH_SHARES, usage: { ...WITH_SHARES.usage!, estimated: false } }
const RUNNERS = '● runner: running · ≈ 31 %   ● bug runner: building · ≈ 9 %   ● tools runner: building · ≈ 4 %   others ≈ 6 %'
const WATCHDOG = '● watchdog on · doctors 1 of 3 in 12 h'
const costOf = (d: BoardData, key: string) => runs(must(board(d, 140, { tools: true }), key)).find(([t]) => /this build/.test(String(t)))

test('a share in % of the week: whole on the states line, a decimal for a build, ≈ only for an estimate', () => {
  const u = WITH_SHARES.usage!
  expect(weekShare(62, u)).toBe('≈ 31 %')
  expect(weekShare(62, LIVE.usage)).toBe('31 %')
  expect(weekShare(4.2, u, 1)).toBe('≈ 2.1 %')
  expect([weekShare(0.5, u), weekShare(0.05, u, 1), weekShare(0, u)]).toEqual(['< 1 %', '< 0.1 %', '≈ 0 %'])
  expect(weekShare(62, { ...u, week_unit: undefined })).toBeNull()                // not calibrated
  expect(weekShare(62, null)).toBeNull()
})

test('the states line: each runner its share after its state, then the others; more lines where one does not hold them', () => {
  const at = (cols: number) => {
    const b = board(WITH_SHARES, cols)
    return ['states', 'states-2', 'states-3', 'states-4'].map((k) => find(b, k)).filter(Boolean).map((n) => said(n))
  }
  expect(at(200)).toEqual([RUNNERS + '   ' + WATCHDOG])
  expect(at(140)).toEqual([RUNNERS, WATCHDOG])
  expect(at(95)).toEqual(['● runner: running · ≈ 31 %   ● bug runner: building · ≈ 9 %   ● tools runner: building · ≈ 4 %',
    'others ≈ 6 %   ' + WATCHDOG])
  expect(at(60)).toEqual(['● runner: running · ≈ 31 %   ● bug runner: building · ≈ 9 %', '● tools runner: building · ≈ 4 %   others ≈ 6 %',
    WATCHDOG])
  expect(said(must(board(LIVE, 200), 'states'))).toMatch(/^● runner: running · 31 %   ● bug runner: building · 9 %/)
  expect(find(board({ ...WITH_SHARES, shares: null }, 140), 'states-2')).toBeUndefined()   // not read yet: one line as before
  expect(find(board({ ...WITH_SHARES, usage: { ...WITH_SHARES.usage!, week_unit: undefined } }, 95), 'states-2')).toBeUndefined()   // no %
  for (const cols of [60, 80, 95, 110, 140]) fits(board(WITH_SHARES, cols, { tools: true }), cols)
})

test('each In flight card: its build alone in % of the week, its usual after it, amber at twice it or more', () => {
  expect(costOf(WITH_SHARES, 'f-meta')).toEqual(['this build ≈ 4.3 %, usual ≈ 1.6 %', 'warning'])
  expect(costOf(LIVE, 'f-meta')).toEqual(['this build 4.3 %, usual 1.6 %', 'warning'])
  expect(costOf(WITH_SHARES, 'bf-meta')).toEqual(['this build ≈ 0.6 %', 'inactive'])      // no build like it yet
  expect(costOf(WITH_SHARES, 'tf-meta')).toEqual(['this build ≈ 0.4 %, usual ≈ 0.3 %', 'inactive'])
  expect(costOf({ ...WITH_SHARES, usage: { ...WITH_SHARES.usage!, week_unit: undefined } }, 'f-meta')).toBeUndefined()   // M units then
})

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
