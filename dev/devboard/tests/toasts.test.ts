// Toasts and the notifications they leave: each event once per session, from the 30 s timer, kept until dismissed.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { inFlow } from '../hooks/layout.ts'
import type { BoardData } from '../hooks/model.ts'
import { endQuestion } from '../hooks/prompts.ts'
import { wrap } from '../hooks/text.ts'
import { noteTone, toasts } from '../hooks/toasts.ts'
import { BUGS_STOPPED, FAILING, RUNNING, STOPPED, STOPPED_BY_YOU } from './fixtures.ts'
import { board, clickTitle, find, findAll, fits, has, labels, must, opened, runs, said, start, stubs, texts } from './kit.tsx'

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

test("a board's or the tools' release: a notification each while fresh, by its own name; the newest app release as before", () => {
  const app = { tag: 'v1.170.6', when: '1 min ago', titles: ['The guard'], minutes: 1 }
  const db = { tag: 'Dev board 1.27.3', kind: 'devboard' as const, sha: 'aa7342c', when: '2 min ago', titles: ['Names main\'s own commits'], minutes: 2 }
  const tools = { tag: 'Tools', kind: 'tools' as const, sha: 'ea51ee8', when: '5 min ago', titles: ['Builders test first'], minutes: 5 }
  const old = { tag: 'Ticket board 0.37.3', kind: 'ticketboard' as const, sha: 'c0f7f06', when: '1 h ago', titles: ['No real names'], minutes: 60 }
  const said = toasts({ ...RUNNING, releases: [app, db, tools, old] }).filter((n) => n.key.startsWith('release:'))
  expect(said.map((n) => [n.key, n.text])).toEqual([['release:v1.170.6', 'Released v1.170.6: The guard'],
    ['release:aa7342c', "Dev board 1.27.3: Names main's own commits"], ['release:ea51ee8', 'Tools: Builders test first']])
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
  const d = { runner: { running: true }, flight: { item: 'Big item.', units: 12, usual: 5, stages: [] },
    bugs: { runner: { running: true, state: 'building' }, flight: { item: 'Small bug.', units: 3, usual: 5, stages: [] } } } as unknown as BoardData
  const costly = toasts(d).filter((n) => n.key.startsWith('costly:'))
  expect(costly.map((n) => n.key)).toEqual(['costly:Big item.'])
  expect(costly[0]?.text).toBe('Big item. has cost 12.0 M, twice a usual build (5.0 M)')
  const title = 'A long notification is cut where it says what happened: "Bug runner: Settings says … while Claude… has co…".'
  expect(toasts({ ...d, flight: { ...d.flight!, item: title } })[0]?.text).toBe(title + ' has cost 12.0 M, twice a usual build (5.0 M)')   // its title whole
  const both = toasts({ ...d, bugs: { ...d.bugs!, flight: { item: 'Big bug.', units: 11, usual: 5, stages: [] } } }).filter((n) => n.key.startsWith('costly:'))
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
  const long = 'not queued: 21-a-long-name.item: ' + 'its title runs on and on '.repeat(5) + 'and its reason is at the end'
  expect(toasts({ ...RUNNING, not_applied: [{ time: '2026-10-13 09:00', lane: '', text: long }] }).find((n) => n.key.startsWith('not-queued:'))?.text)
    .toBe('Inbox: ' + long)   // its reason whole
})

test('notifications: folded to one line; open, newest first, coloured by kind, × on each and Mark all as seen', () => {
  const notes = [{ key: 'release:v1.78.0', text: 'Released v1.78.0', at: 1000 }, { key: 'stopped:01:00:', text: 'Runner stopped: x', at: 3000 },
    { key: 'costly:Big', text: 'Big has cost 12.0 M', at: 2000 }]
  expect(find(board(RUNNING, 120, { notify: true }), 'notify')).toBeUndefined()
  const folded = board(RUNNING, 120, { notes })
  expect(inFlow(must(folded, 'notify')).length).toBe(1)
  expect([said(must(folded, 'notify-h')), labels(folded, 'notify-h')]).toEqual(['▸ NOTIFICATIONS  3 new · Runner stopped: x', []])
  const open = board(RUNNING, 120, { notes, notify: true })
  expect([said(must(open, 'notify-h')).trim(), labels(open, 'notify-h')]).toEqual(['▾ NOTIFICATIONS', ['Mark all as seen']])
  const rows = inFlow(must(open, 'notify')).slice(1)
  expect(rows.map((r) => texts(r).slice(1).join(''))).toEqual(['● Runner stopped: x', '● Big has cost 12.0 M', '● Released v1.78.0'])
  expect(rows.map((r) => runs(r)[2]?.[1])).toEqual(['error', 'warning', 'success'])   // newest first, coloured by kind
  expect(texts(rows[0])[0]).toMatch(/^\d\d:\d\d  $/)
  expect(rows.map((r) => labels(open, String(r.props?.key)))).toEqual([['×'], ['×'], ['×']])   // a short one is one line, its ×
  expect([noteTone('stopped:x'), noteTone('costly:x'), noteTone('release:x'), noteTone('other')]).toEqual(['error', 'warning', 'success', 'permission'])
})

// 200 characters: 20 words of 9 and a full stop
const LONG = Array.from({ length: 20 }, (_, i) => 'note' + String(i).padStart(5, '0')).join(' ') + '.'

test('notifications: a long one is cut with … to one row, × on it; the pointer on it opens it whole, wrapped under its text, the × on its first line', () => {
  const notes = [{ key: 'costly:Long', text: LONG, at: 1000 }]
  expect(LONG.length).toBe(200)
  expect(inFlow(must(board(RUNNING, 80, { notes }), 'notify')).length).toBe(1)
  const cut = board(RUNNING, 80, { notes, notify: true })
  expect(inFlow(must(cut, 'cl-n-0')).length).toBe(1)                          // the pointer is not on it: one row, cut
  expect(texts(must(cut, 'cl-n-0')).join('').endsWith('…')).toBe(true)
  expect(labels(cut, 'n-0')).toEqual(['×'])
  const open = board(RUNNING, 80, { notes, notify: true, line: { card: 'notify', line: 'n-0' } })
  const lines = inFlow(must(open, 'cl-n-0'))                       // 61 columns of text: 76 inside, 9 the time and dot, 6 the ×
  expect(lines.length).toBe(4)
  expect(lines.map((l) => texts(l).at(-1)).join(' ')).toBe(LONG)             // its words, all of them, in order
  expect(lines.slice(1).map((l) => texts(l)[0])).toEqual(['         ', '         ', '         '])   // under the text, not the time
  expect(lines.map((l) => runs(l).at(-1)?.[1])).toEqual(['warning', 'warning', 'warning', 'warning'])
  expect(labels(open, 'n-0-0')).toEqual(['×'])
  expect(lines.slice(1).map((l) => findAll(l, 'Button').length)).toEqual([0, 0, 0])
  for (const cols of [60, 80, 95, 110, 140]) {
    fits(board(RUNNING, cols, { notes, notify: true }), cols)
    fits(board(RUNNING, cols, { notes, notify: true, line: { card: 'notify', line: 'n-0' } }), cols)
  }
})

test('wrap: whole words on lines of the width; a word longer than a line broken in it; nothing lost', () => {
  expect(wrap('one two three four', 9)).toEqual(['one two', 'three', 'four'])
  expect(wrap('ab abcdefghij c', 4)).toEqual(['ab', 'abcd', 'efgh', 'ij c'])
  expect(wrap('', 10)).toEqual([''])
  expect(wrap('two  spaces\nand a line', 40)).toEqual(['two spaces and a line'])
})

test('notifications: × dismisses that one, Mark all as seen the rest, and the card goes', async ($, on) => {
  const { clock } = stubs(on, [STOPPED])
  const ui = await opened($, 140)
  await clock.advance(30000)
  await has(ui, 'NOTIFICATIONS')
  await has(ui, '3 new')                                                          // folded: the title line counts them
  await clickTitle(ui, 'notify')
  await has(ui, /^Test failed: test_uninstall_from_settings/)
  await ui.press({ key: 'n-x-1' })                                                // the second newest: the failed test
  expect(await ui.find({ type: 'Text', text: /^Test failed: test_uninstall_from_settings/ })).toBeUndefined()
  await has(ui, 'Runner stopped: the build session did not finish')
  await ui.press({ key: 'n-all' })
  expect(await ui.find({ key: 'notify' })).toBeUndefined()
})

test('stopped by you: no toast for it, the board says it once in amber', () => {
  expect(toasts(STOPPED_BY_YOU).map((n) => n.key).filter((k) => /^(stopped|bugs-stopped|stuck):/.test(k))).toEqual([])
})
