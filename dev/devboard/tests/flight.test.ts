// What is in flight: the journey bar, both runners' In flight cards with their cost, and the Tests heading's words.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { journeyCells, journeyShape, nowAt } from '../hooks/journey.ts'
import { PALETTES } from '../hooks/palette.ts'
import { statusLine } from '../hooks/status.ts'
import { BUGS_BUILDING, BUGS_OFF, BUGS_STOPPED, BUILDING_FLIGHT, FAILING, JOB, JOB_CHANGED, JOB_CHANGED_RUNNING, JOB_FAILED, JOB_NIGHTLY,
  JOB_OFF, JOB_RUNNING, JOURNEY, RUNNING, SHIPPING, STOPPED } from './fixtures.ts'
import { board, drawBoard, edgeOf, find, findAll, fits, has, labels, must, nowSaid, opened, rgb, runs, said, stubs, texts } from './kit.tsx'

test('the journey: one segment per stage by its weight, done full, the running one to its fraction, now its fill\'s end', () => {
  const shape = journeyShape(JOURNEY, 88)
  const lens = [0, 1, 2, 3].map((s) => shape.filter((c) => c.stage === s).length)
  expect(lens.reduce((a, b) => a + b, 0) + 3).toBe(88)
  expect(lens[0]).toBeGreaterThan(lens[1]!)                 // 43 against 38
  expect(lens[2]).toBeLessThan(lens[3]!)                    // 1 against 3
  expect(shape.filter((c) => c.stage === 0).every((c) => c.role === 'done')).toBe(true)
  const fill = shape.filter((c) => c.role === 'fill').length
  expect(fill).toBe(Math.round(0.28 * lens[1]!))
  expect(nowAt(shape)).toBe(lens[0]! + 1 + fill - 1)                                     // the fill ends where now is
  expect([shape[nowAt(shape)!]!.role, shape[nowAt(shape)! + 1]!.role]).toEqual(['fill', 'track'])
  expect([...new Set(shape.map((c) => c.role))].sort()).toEqual(['done', 'fill', 'gap', 'track'])   // no cell of its own
  expect(shape.filter((c) => (c.stage || 0) >= 2).every((c) => c.role === 'track')).toBe(true)
})

test('the journey moves: frames change only the running fill, done stays still', () => {
  const p = PALETTES.dark
  const shape = journeyShape(JOURNEY, 88)
  const a = journeyCells(shape, p, 2)
  const b = journeyCells(shape, p, 6)
  const changed = a.map((c, i) => (c[1] && b[i]![1] && rgb(c[1]) !== rgb(b[i]![1]!) ? shape[i]!.role : null)).filter(Boolean)
  expect(changed.length).toBeGreaterThan(0)
  expect(new Set(changed)).toEqual(new Set(['fill']))
  expect(a.map((c) => c[0]).join('')).toMatch(/^━+ ━+ ━+ ━+$/)                            // unbroken: no mark cuts it
})

test('cost: the build so far against the usual build, amber at twice it; each release its cost', () => {
  const meta = (d: typeof RUNNING) => runs(must(board(d, 140), 'f-meta'))
  expect(meta(RUNNING).find(([t]) => /usual/.test(String(t)))).toEqual(['1.03 M of a usual 3.2 M', 'inactive'])
  const dear = { ...RUNNING, flight: { ...BUILDING_FLIGHT, units: 7.1 } }
  expect(meta(dear).find(([t]) => /usual/.test(String(t)))).toEqual(['7.10 M of a usual 3.2 M', 'warning'])
  expect(meta(SHIPPING).filter(([t]) => /usual/.test(String(t))).map(([, c]) => c)).toEqual(['warning'])     // 8.60 M is more than twice
  expect(runs(must(board(RUNNING, 140), 'r0')).at(-1)).toEqual(['3.20 M units', 'inactive'])
})

test('the bug runner: its own In flight, a stage a line where narrow, and its state in words', () => {
  const { tree, moving } = drawBoard({ ...SHIPPING, bugs: BUGS_BUILDING }, 95)
  const card = must(tree, 'bug-flight')
  expect([said(must(card, 'bug-flight-h')), said(must(card, 'bf-word'))]).toEqual(['▾ IN FLIGHT', 'building'])
  expect(said(must(card, 'bf-title'))).toBe('Bug number 1')
  expect(moving.find((m) => m.key === 'journey-bugs')?.draw).toMatchObject({ kind: 'journey', live: true })
  expect(said(must(card, 'st-bug-Check'))).toBe('✓ Check   01:20           scripts parse')
  expect(findAll(must(card, 'st-bug-Release'), 'Raster')[0]?.props?.key).toBe('spin-bug-release')
  expect(moving.find((m) => m.key === 'spin-bug-release')?.draw).toEqual({ kind: 'spin' })
  expect(said(must(card, 'bf-next'))).toMatch(/^◐ Next bug: Bug number 2 +2 of ~15 min$/)
  expect(texts(must(board(RUNNING, 95), 'bug-flight')).join('|')).toBe('▾ |IN FLIGHT|waiting for a bug|No bug queued. It looks at main every 5 min.')
  const stopped = must(board({ ...RUNNING, bugs: BUGS_STOPPED }, 95), 'bug-flight')
  expect(edgeOf(stopped)).toBe('error')
  expect(texts(stopped).join('|')).toMatch(/stopped at 01:40\|why   \|the build session did not finish\|on    \|Bug number 2\.\|Start it again with \|run-queue\.sh start\|\./)
  expect(edgeOf(must(board({ ...RUNNING, bugs: BUGS_OFF }, 95), 'bug-flight'))).toBe('warning')
  expect(['now-runner', 'now-bugs'].map((k) => nowSaid(board(RUNNING, 95), k))).toEqual(['● runner running', '● bug runner waiting for a bug'])
  expect(statusLine({ ...SHIPPING, bugs: BUGS_BUILDING })).toBe('release █████───── 2/~4 min · bug release 1/~3 min · tests v1.72.3 10/~38 min · week 20 %')
  expect(statusLine({ ...RUNNING, bugs: BUGS_STOPPED })).toMatch(/· ✕ bug runner stopped ·/)
})

test('the Tests heading: Start while the tests job does not run, Resume while you paused it, Pause else; Log after a failed run', () => {
  const buttons = (d: BoardData) => labels(board(d, 95), 'group-tests-head')
  expect(buttons(RUNNING)).toEqual(['Pause'])
  expect(buttons(STOPPED)).toEqual(['Start'])                                  // a button, never a command to type
  expect(buttons({ ...RUNNING, lane_pauses: { tests: '03:18' } })).toEqual(['Resume'])
  expect(buttons(FAILING)).toEqual(['Pause', 'Log'])
})

test('the status line says the failed tests run', () => {
  expect(statusLine(FAILING)).toMatch(/· v1\.72\.3 tests failed · week 20 %$/)
})

test("the tests job's words are the first line of the Tests In flight: the job running, changed files or the night's suite, paused, a failed check that is no test", () => {
  const says = (j: BoardData['tests_job'], d: Partial<BoardData> = {}) => {
    const b = board({ ...SHIPPING, ...d, tests_job: j }, 140)
    expect(said(must(b, 'group-tests-h'))).not.toMatch(/last run|failing|paused|not running|v1\./)   // the heading is every lane's
    const line = find(b, 'tsf-job')
    return line ? said(line) : ''
  }
  expect(says(JOB_CHANGED_RUNNING)).toBe('')                                      // running: the Testing line under the card says it
  expect(says(JOB_CHANGED)).toMatch(/^Last run v1\.72\.2 · passed$/)
  expect(says({ ...JOB, state: 'paused', tag: 'v1.72.3' })).toBe('Tests job paused')
  expect(says({ ...JOB_FAILED, failed: [{ test: 'check.no-personal-or-company-strings', error: '', queued: true, already: false },
    { test: 'test_x.A.test_b', error: '', queued: false, already: true }, { test: 'test_x.A.test_c', error: '' }] })).toMatch(/^Last run v1\.72\.3 · 3 failing · 2 queued$/)
  expect(says({ ...JOB_FAILED, failed: [] })).toMatch(/^Last run v1\.72\.3 · failed$/)
  expect(says(JOB_OFF, { lane_pauses: { tests: '03:18' } })).toBe('Tests job not running')       // off wins over a pause
  for (const cols of [60, 80, 140]) fits(board(FAILING, cols), cols)
})

