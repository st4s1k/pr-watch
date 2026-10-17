// What is in flight: the journey bar, both runners' In flight cards with their cost, and the tests job.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { journeyCells, journeyShape, nowAt } from '../hooks/journey.ts'
import { PALETTES } from '../hooks/palette.ts'
import { statusLine } from '../hooks/status.ts'
import { BUGS_BUILDING, BUGS_OFF, BUGS_STOPPED, BUILDING_FLIGHT, FAILING, JOB, JOB_CHANGED, JOB_CHANGED_RUNNING, JOB_FAILED, JOB_NIGHTLY,
  JOB_OFF, JOB_RUNNING, JOURNEY, RUNNING, SHIPPING, STOPPED } from './fixtures.ts'
import { board, drawBoard, edgeOf, find, findAll, has, labels, must, nowSaid, opened, rgb, runs, said, stubs, texts } from './kit.tsx'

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
  expect([said(must(card, 'bug-flight-h')), said(must(card, 'bf-word'))]).toEqual(['▾ BUGS IN FLIGHT', 'building'])
  expect(said(must(card, 'bf-title'))).toBe('Bug number 1')
  expect(moving.find((m) => m.key === 'journey-bugs')?.draw).toMatchObject({ kind: 'journey', live: true })
  expect(said(must(card, 'st-bug-Check'))).toBe('✓ Check   01:20           scripts parse')
  expect(findAll(must(card, 'st-bug-Release'), 'Raster')[0]?.props?.key).toBe('spin-bug-release')
  expect(moving.find((m) => m.key === 'spin-bug-release')?.draw).toEqual({ kind: 'spin' })
  expect(said(must(card, 'bf-next'))).toMatch(/^◐ Next bug: Bug number 2 +2 of ~15 min$/)
  expect(texts(must(board(RUNNING, 95), 'bug-flight')).join('|')).toBe('▾ |BUGS IN FLIGHT|waiting for a bug|No bug queued. It looks at main every 5 min.')
  const stopped = must(board({ ...RUNNING, bugs: BUGS_STOPPED }, 95), 'bug-flight')
  expect(edgeOf(stopped)).toBe('error')
  expect(texts(stopped).join('|')).toMatch(/stopped at 01:40\|why   \|the build session did not finish\|on    \|Bug number 2\.\|Start it again with \|run-queue\.sh start\|\./)
  expect(edgeOf(must(board({ ...RUNNING, bugs: BUGS_OFF }, 95), 'bug-flight'))).toBe('warning')
  expect(['now-runner', 'now-bugs'].map((k) => nowSaid(board(RUNNING, 95), k))).toEqual(['● runner running', '● bug runner waiting for a bug'])
  expect(statusLine({ ...SHIPPING, bugs: BUGS_BUILDING })).toBe('release █████───── 2/~4 min · bug release 1/~3 min · tests v1.72.3 10/~38 min · week 20 %')
  expect(statusLine({ ...RUNNING, bugs: BUGS_STOPPED })).toMatch(/· ✕ bug runner stopped ·/)
})

test('the tests job: running with its minutes of the last full suite and a bar, the next tag waiting', () => {
  const { tree, moving } = drawBoard({ ...SHIPPING, tests_job: { ...JOB_RUNNING, next: 'v1.72.4' } }, 140)
  const card = must(tree, 'tests')
  expect(texts(card).filter((t) => t.trim()).join('|'))
    .toBe('▾ |TESTS JOB|the full suite| v1.72.3|  running|10| of ~38 min|ends ~11:43 · ~1094 tests|v1.72.4 waits')
  expect(findAll(must(card, 't-run'), 'Raster')[0]?.props?.key).toBe('spin-job')
  expect(moving.find((m) => m.key === 'spin-job')?.draw).toEqual({ kind: 'spin' })
  expect(moving.find((m) => m.key === 'job-bar')?.draw).toMatchObject({ kind: 'journey', live: true })
  const rerun = must(board({ ...SHIPPING, tests_job: { ...JOB_RUNNING, rerunning: 2 } }, 95), 't-x')
  expect(runs(rerun)).toEqual([['rerunning 2 failed tests, 4 at a time', 'warning']])
  const failing = must(board({ ...SHIPPING, tests_job: { ...JOB_RUNNING, failing_now: 1 } }, 95), 't-x')
  expect(runs(failing)).toEqual([['1 failed so far, rerun later', 'error']])
})

test("the tests job's title says which kind ran: the changed files' tests (no bar, no estimate) or the night's full suite", () => {
  const { tree, moving } = drawBoard({ ...SHIPPING, tests_job: JOB_CHANGED_RUNNING }, 140)
  expect(texts(must(tree, 'tests')).filter((t) => t.trim()).join('|'))
    .toBe("▾ |TESTS JOB|changed files' tests| v1.72.3|  running|2| min")
  expect(moving.find((m) => m.key === 'job-bar')).toBeUndefined()
  expect(texts(must(board({ ...RUNNING, tests_job: JOB_CHANGED }, 95), 'tests')).filter((t) => t.trim()).join('|'))
    .toBe('▾ |TESTS JOB|changed: 212 tests|✓| v1.72.2 passed|4 min · yesterday 23:59')
  expect(texts(must(board({ ...RUNNING, tests_job: JOB_NIGHTLY }, 95), 'tests')).filter((t) => t.trim()).join('|'))
    .toBe('▾ |TESTS JOB|nightly: full suite|✓| v1.72.2 passed|38 min · yesterday 23:59|1094 tests')
  for (const j of [JOB_CHANGED_RUNNING, JOB_CHANGED, JOB_NIGHTLY]) {
    expect(said(must(board({ ...SHIPPING, tests_job: j }, 140), 'tests-h'))).not.toContain('…')   // whole beside Pause
  }
})

test('the tests job: passed with how long and when; idle waits for a release; not running in amber', () => {
  const passed = must(board({ ...RUNNING, tests_job: { ...JOB, state: 'passed', flaky: 2 } }, 95), 'tests')
  expect(texts(passed).filter((t) => t.trim()).join('|'))
    .toBe('▾ |TESTS JOB|the full suite|✓| v1.72.2 passed|38 min · yesterday 23:59|1094 tests · 2 flaky tests, in flaky.log')
  expect(texts(must(board(RUNNING, 95), 'tests')).slice(0, 5).join('|')).toBe('▾ |TESTS JOB|waits for a release|✓| v1.72.2 passed')
  for (const d of [RUNNING, { ...SHIPPING, tests_job: JOB_RUNNING }, { ...RUNNING, lane_pauses: { tests: '03:18' } }]) {
    expect(said(must(board(d, 140), 'tests-h'))).not.toContain('…')   // beside Pause in the side column: whole words
  }
  const off = must(board(STOPPED, 95), 'tests')
  expect(edgeOf(off)).toBe('warning')
  expect(texts(off).filter((t) => t.trim()).slice(0, 7).join('|'))
    .toBe('▾ |TESTS JOB|not running|New releases go untested.|✓| v1.72.2 passed|38 min · yesterday 23:59')
  expect(labels(board(STOPPED, 95), 'tests-h')).toEqual(['Start'])             // a button, never a command to type
  expect(said(must(board({ ...RUNNING, tests_job: { ...JOB_OFF, result: null, stopped: true, tag: 'v1.72.3' } }, 95), 't-stop')))
    .toBe('It stopped during v1.72.3.')
  expect(said(must(board({ ...RUNNING, tests_job: { ...JOB, result: null, tag: '' } }, 95), 't-none'))).toBe('Nothing tested yet.')
})

test('the tests job paused by you: Resume beside its title, since when and what Resume does; two lines when narrow', () => {
  const held = { ...RUNNING, lane_pauses: { tests: '03:18' } }
  const card = must(board(held, 95), 'tests')
  expect(labels(board(held, 95), 'tests-h')).toEqual(['Resume'])
  expect(texts(card).filter((t) => t.trim()).slice(0, 6).join('|'))
    .toBe('▾ |TESTS JOB|paused| ‖ | Paused by you since 03:18| · tests the newest release at Resume')
  expect(runs(must(card, 't-paused'))[1]).toEqual([' Paused by you since 03:18', 'warning'])
  const wide = must(board(held, 140), 'tests')                    // beside the lanes: too narrow for one line
  expect([said(must(wide, 't-paused')), said(must(wide, 't-resume'))]).toEqual([' ‖  Paused by you since 03:18',
    'Resume tests the newest release.'])
  const next = must(board({ ...held, tests_job: { ...JOB, state: 'paused', tag: 'v1.72.3' } }, 95), 'tests')
  expect(texts(next).filter((t) => t.trim()).slice(0, 3).join('|')).toBe('▾ |TESTS JOB|paused: v1.72.3 waits for Resume')
  expect(labels(board(RUNNING, 95), 'tests-h')).toEqual(['Pause'])
  expect(find(must(board(RUNNING, 95), 'tests'), 't-paused')).toBeUndefined()
})

test('a failed tests job run shows in red: its tests and the bug items queued, in the status line too', async ($, on) => {
  const { calls } = stubs(on, [FAILING])
  const ui = await opened($, 140)
  expect((await ui.find({ type: 'Text', text: ' v1.72.3 failed' }))?.props.color).toBe('error')
  expect((await ui.find({ type: 'Text', text: '1 failed · 1 bug item queued' }))?.props.color).toBe('error')
  await has(ui, '  test_a_hidden_page_runs_nothing')
  await has(ui, 'queued')
  await has(ui, '41 min · 11:46')
  expect(calls.status.at(-1)).toMatch(/· v1\.72\.3 tests failed · week 20 %$/)
  const already = { ...JOB_FAILED, failed: [{ ...JOB_FAILED.failed[0]!, queued: false, already: true },
    { test: 'test_x.A.test_b', error: '', queued: false, already: false }] }
  const card = must(board({ ...SHIPPING, tests_job: already }, 95), 'tests')
  expect(said(must(card, 't-r2'))).toBe('2 failed · 1 bug item queued')
  expect(texts(must(card, 't-f0')).at(-1)).toBe('already queued')
})

test('a failed check that is no test is named on the tests job card', () => {
  const j = { ...JOB_RUNNING, state: 'idle', result: 'failed', minutes: 21, at: '19:05',
    failed: [{ test: 'check.no-personal-or-company-strings-in-tracked-files', error: '', queued: true, already: false }] }
  expect(texts(must(board({ ...SHIPPING, tests_job: j }, 140), 'tests')).join('|')).toMatch(/1 failed · 1 bug item queued\|  no-personal-or-company-strings/)
})
