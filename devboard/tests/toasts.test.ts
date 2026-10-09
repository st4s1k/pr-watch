// Toasts and the notifications they leave: each event once per session, from the 30 s timer, kept until dismissed.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { inFlow } from '../hooks/layout.ts'
import type { BoardData } from '../hooks/model.ts'
import { endQuestion } from '../hooks/prompts.ts'
import { noteTone, toasts } from '../hooks/toasts.ts'
import { BUGS_STOPPED, FAILING, RUNNING, STOPPED, STOPPED_BY_YOU } from './fixtures.ts'
import { board, find, has, labels, must, opened, runs, start, stubs, texts } from './kit.tsx'

test('toasts: a stop, a failed test, a new release and a Stuck row, each once; releases before the session stay quiet', async ($, on) => {
  const later = { ...STOPPED, releases: [{ tag: 'v1.73.0', when: '11:58', titles: ['The tests never show a notification'], cost: 8.6 }, ...STOPPED.releases!] }
  const { calls, clock } = stubs(on, [STOPPED, STOPPED, STOPPED, later])   // read at 1 s, then every 30 s
  await start($)
  await clock.advance(30000)
  expect(calls.toasts).toEqual([
    'Runner stopped: the build session did not finish',
    'Test failed: test_uninstall_from_settings: AssertionError: 1 != 0 : its server stopped',
    'Stuck: 1 bug waits: the bug runner is not running',
  ])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(3)
  await clock.advance(30000)
  expect(calls.toasts.slice(3)).toEqual(['Released v1.73.0: The tests never show a notification'])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(4)
})

// still: the pane open without its frames, which took over the mock clock's 10 s of real time on a busy Mac
test('toasts come from the 30 s timer even while the pane is open, and say nothing new twice', async ($, on) => {
  const { calls, clock } = stubs(on, [FAILING], { still: true })
  await opened($, 95)
  await clock.advance(5000)
  expect(calls.toasts).toEqual([])
  await clock.advance(25000)
  expect(calls.toasts).toEqual(['Tests failed on v1.72.3: test_a_hidden_page_runs_nothing · 1 bug item queued',
    "The tests never show a notification on the Mac's screen has cost 8.6 M, twice a usual build (3.2 M)"])   // its build ran at 2.7x
  expect(toasts(FAILING).map((n) => n.key)).toEqual(['release:v1.72.3', 'tests-failed:v1.72.3', "costly:The tests never show a notification on the Mac's screen"])
  await clock.advance(30000)
  expect(calls.toasts.length).toBe(2)                                             // nothing new: no third
})

test('a bug runner that stops: one toast, its Stuck row not told twice; End on its build says what follows', () => {
  const d = { ...RUNNING, bugs: BUGS_STOPPED, stuck: [{ key: 'bugs-stopped:01:40:x', tone: 'error' as const, what: 'bug runner stopped: the build session did not finish', since: '01:40', minutes: null }] }
  expect(toasts(d).filter((n) => !n.quiet).map((n) => n.text)).toEqual(['Bug runner stopped: the build session did not finish'])
  expect(endQuestion({ label: 'build', pid: '9002', minutes: 2, lane: 'bugs' }))
    .toBe("End the bug runner's build session (pid 9002, 2 min in)? The bug runner stops; the watchdog does not start it again.")
  expect(endQuestion({ label: 'build', pid: '99104', minutes: 15, lane: '' })).toMatch(/^End the runner's build session/)
})

test('a lane out of doctors toasts only while it is down: amber is no alarm', () => {
  const row = (tone: 'error' | 'warning') => ({ key: 'doctors:tests:17:09', tone, what: 'tests job: 3 of 3 doctors used, next free at 17:09', since: '', minutes: null })
  const said = (tone: 'error' | 'warning') => toasts({ ...RUNNING, stuck: [row(tone)] }).filter((n) => n.key.startsWith('stuck:')).map((n) => n.text)
  expect(said('warning')).toEqual([])
  expect(said('error')).toEqual(['Stuck: tests job: 3 of 3 doctors used, next free at 17:09'])
})

test('a build at twice its usual cost toasts once, for either runner', () => {
  const d = { runner: { running: true }, flight: { item: 'Big item.', units: 12, stages: [] }, usual_build: 5,
    bugs: { runner: { running: true, state: 'building' }, flight: { item: 'Small bug.', units: 3, stages: [] }, usual_build: 5 } } as unknown as BoardData
  const costly = toasts(d).filter((n) => n.key.startsWith('costly:'))
  expect(costly.map((n) => n.key)).toEqual(['costly:Big item.'])
  expect(costly[0]?.text).toBe('Big item. has cost 12.0 M, twice a usual build (5.0 M)')
  const both = toasts({ ...d, bugs: { ...d.bugs!, flight: { item: 'Big bug.', units: 11, stages: [] } } }).filter((n) => n.key.startsWith('costly:'))
  expect(both.map((n) => n.text)[1]).toMatch(/^Bug runner: Big bug\./)
})

test('an inbox file not applied toasts once, red, for either inbox', () => {
  const d = { ...RUNNING, not_applied: [
    { time: '2026-10-07 03:26', lane: '', text: 'not queued: 18-card-top.item: its first line starts with a number' },
    { time: '2026-10-07 03:30', lane: 'bugs', text: 'not dropped: remove-x.txt: not found: X' }] }
  const said = toasts(d).filter((n) => n.key.startsWith('not-queued:'))
  expect(said.map((n) => n.text)).toEqual(['Inbox: not queued: 18-card-top.item: its first line starts with a number',
    'Bugs inbox: not dropped: remove-x.txt: not found: X'])
  expect(said.map((n) => [noteTone(n.key), n.quiet])).toEqual([['error', undefined], ['error', undefined]])
  expect(new Set(said.map((n) => n.key)).size).toBe(2)
})

test('notifications: folded to one line; open, newest first, coloured by kind, × on each and Mark all as seen', () => {
  const notes = [{ key: 'release:v1.78.0', text: 'Released v1.78.0', at: 1000 }, { key: 'stopped:01:00:', text: 'Runner stopped: x', at: 3000 },
    { key: 'costly:Big', text: 'Big has cost 12.0 M', at: 2000 }]
  expect(find(board(RUNNING, 120, { notify: true }), 'notify')).toBeUndefined()
  const folded = board(RUNNING, 120, { notes })
  expect(inFlow(must(folded, 'notify')).length).toBe(1)
  expect(labels(folded, 'n-h')).toEqual(['Show'])
  const open = board(RUNNING, 120, { notes, notify: true })
  expect(labels(open, 'n-h')).toEqual(['Hide', 'Mark all as seen'])
  const rows = inFlow(must(open, 'notify')).slice(1)
  expect(rows.map((r) => texts(r).slice(1).join(''))).toEqual(['● Runner stopped: x', '● Big has cost 12.0 M', '● Released v1.78.0'])
  expect(rows.map((r) => runs(r)[2]?.[1])).toEqual(['error', 'warning', 'success'])   // newest first, coloured by kind
  expect(texts(rows[0])[0]).toMatch(/^\d\d:\d\d  $/)
  expect(rows.map((r) => labels(open, String(r.props?.key)))).toEqual([['×'], ['×'], ['×']])
  expect([noteTone('stopped:x'), noteTone('costly:x'), noteTone('release:x'), noteTone('other')]).toEqual(['error', 'warning', 'success', 'permission'])
})

test('notifications: × dismisses that one, Mark all as seen the rest, and the card goes', async ($, on) => {
  const { clock } = stubs(on, [STOPPED])
  const ui = await opened($, 140)
  await clock.advance(30000)
  await has(ui, 'NOTIFICATIONS')
  await has(ui, '  3 new')
  await ui.press({ key: 'n-fold' })
  await has(ui, /^Test failed: test_uninstall_from_settings/)
  await ui.press({ key: 'n-x-1' })                                                // the second newest: the failed test
  expect(await ui.find({ type: 'Text', text: /^Test failed: test_uninstall_from_settings/ })).toBeUndefined()
  await has(ui, '  2 new')
  await has(ui, 'Runner stopped: the build session did not finish')
  await ui.press({ key: 'n-all' })
  expect(await ui.find({ key: 'notify' })).toBeUndefined()
})

test('stopped by you: no toast for it, the board says it once in amber', () => {
  expect(toasts(STOPPED_BY_YOU).map((n) => n.key).filter((k) => /^(stopped|bugs-stopped|stuck):/.test(k))).toEqual([])
})
