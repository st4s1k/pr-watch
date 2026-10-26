// /progress laid out in named sections, one line per thing (specs/progress-format.txt, the look the maintainer
// accepted): the sections in their order, one with nothing in it left out, a long title cut with "…", at most three
// releases listed, and today's releases read for it. Nothing real is read: made-up reads (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Release } from '../hooks/model.ts'
import { itemsIn } from '../hooks/reader/parked.ts'
import { read } from '../hooks/reader/progress.ts'
import { LINE } from '../hooks/reader/text.ts'
import { text } from '../hooks/reader/words.ts'
import { BACK_ROW, JOB_OFF, JOB_RUNNING, STOPPED } from './fixtures.ts'
import { fakeIo, STATE } from './world.ts'

const TODAY = 'today'
const release = (tag: string, time: string, title: string): Release => ({ tag, time, when: time, titles: [title] })
const RELEASES = [
  ...Array.from({ length: 24 }, (_, i) => release('v1.' + (91 + i) + '.0', '09:00', 'Item ' + i)),
  release('v1.106.0', '12:35', 'The logs are one sheet: Events, Activity and Errors'),
  release('v1.106.1', '15:33', 'Settings: Uninstall at the foot, clear Check and Undo'),
  release('v1.106.2', '15:53', "A card's running review shows its steps in the stage line's ring"),
]

// The read behind the accepted look
const SPEC: BoardData = {
  now: '16:08', inbox: [], failing: [], testing: null,
  released: RELEASES,
  runner: { running: true },
  building: { item: 'Logs: every tab newest on top.', minutes: 15, seconds: 0, note: 'waiting for its review', label: 'build' },
  watchdog: { running: true, doctors: 0, doctors_max: 3, last: '' },
  tests_job: { ...JOB_RUNNING, tag: 'v1.106.2', minutes: 3, expected: 14, ends: '16:20' },
  tools: { queue: { next: [], count: 1 }, runner: { running: true, state: 'building' },
    flight: { item: 'The groom runs once a day', stages: [], stage: 'build', since: '', note: '', branch: 'b' } },
  bugs: { runner: { running: false, state: 'stopped', stopped: { time: '04:05', why: 'a rebase failed on "test_changed … fails on v1.92.0"' } },
    queue: { next: [], count: 11 }, inbox: Array.from({ length: 9 }, (_, i) => 'Bug ' + i) },
  queue: { next: [], count: 3, parked: [], flaky: [], questions: [], groom: { when: 'Wed 03:10', dropped: 0, asks: [
    { list: 'bugs', title: 'stage line draws its circles over the line', why: 'fixed in 37281a8' },
    { list: 'bugs', title: 'test_send_to_my_session … fails on v1.97.0', why: 'it has passed every run since v1.98.0' }] } },
  usage: { window: 5, window_resets: '', week: 96, week_resets: '', calendar: 33, pace: '63 % ahead', gate_points: 0, gate_on: false },
}

test('the sections in their order, as the accepted look has them', () => {
  expect(text(SPEC, TODAY)).toEqual([
    'PR Watch dev · 16:08',
    '',
    'Released today: 27 (v1.91.0 to v1.106.2); the last three:',
    "  15:53  v1.106.2  A card's running review shows its steps in the stage line's ring",
    '  15:33  v1.106.1  Settings: Uninstall at the foot, clear Check and Undo',
    '  12:35  v1.106.0  The logs are one sheet: Events, Activity and Errors',
    '',
    'Running now',
    '  Build   Logs: every tab newest on top · 15 min · waiting for its review',
    '  Tests   v1.106.2, full suite · 3 of ~14 min · ends about 16:20',
    '  Tools   The groom runs once a day · building',
    '  Bugs    stopped since 04:05: a rebase failed on "test_changed … fails on v1.92.0"',
    '          11 in its list, 9 more in the inbox',
    '',
    'Needs your answer',
    '  1. Drop bug "stage line draws its circles over the line"? Fixed in 37281a8.',
    '  2. Drop bug "test_send_to_my_session … fails on v1.97.0"? It has passed every run since v1.98.0.',
    '',
    'Usage',
    '  96.0 % of the week · calendar 33.0 % · 63 points ahead · builds never wait',
  ])
})

test('an error that came back after its fix shipped is one line under Running now, none when none did', async () => {
  const counts = (n: number) => ({ handled_today: 1, in_progress: 1, done: 0, came_back: n })
  const one = text({ ...SPEC, errors: [BACK_ROW], errors_counts: counts(1) }, TODAY)
  expect(one[one.indexOf('          11 in its list, 9 more in the inbox') + 1])
    .toBe('  Errors  1 came back this week, after v1.156.3: Background reviews still run git log')
  const store = [{ id: 'e5', taken: '2026-10-07T09:00:00', outcome: { ...BACK_ROW.outcome, at: '2026-10-07T09:01:00' } }]
  const io = fakeIo({ files: { [STATE + '/errors.json']: JSON.stringify(store) }, now: new Date(2026, 9, 7, 10, 0) })
  expect((await read(io, { json: false, peek: true })).data.errors_counts?.came_back).toBe(1)   // /progress reads it too
  const two = text({ ...SPEC, errors: [BACK_ROW], errors_counts: counts(2) }, TODAY)
  expect(two).toContain('  Errors  2 came back this week, the last after v1.156.3: Background reviews still run git log')
  expect(text({ ...SPEC, errors: [BACK_ROW], errors_counts: counts(0) }, TODAY).some((l) => l.startsWith('  Errors'))).toBe(false)
})

test('a section with nothing in it is left out', () => {
  const bare: BoardData = { ...SPEC, released: [], usage: null, queue: { ...SPEC.queue!, groom: null }, tools: undefined, bugs: undefined,
    tests_job: null }
  expect(text(bare, TODAY)).toEqual(['PR Watch dev · 16:08', '', 'Running now',
    '  Build   Logs: every tab newest on top · 15 min · waiting for its review'])
})

test('a long title is cut to one line with "…", and no line is longer than LINE', () => {
  const long = 'A title that goes on and on, '.repeat(6)
  const lines = text({ ...SPEC, released: [release('v1.106.3', '16:00', long)], building: { ...SPEC.building!, item: long } }, TODAY)
  const row = lines.find((l) => l.startsWith('  16:00  v1.106.3  '))!
  expect([row.length, row.endsWith('…')]).toEqual([LINE, true])
  const build = lines.find((l) => l.startsWith('  Build   '))!                // the title cut first, then the line
  expect(build).toStartWith('  Build   A title that goes on and on, A title that goes on and on, A… · 15 min · waiting')
  expect(lines.filter((l) => l.length > LINE)).toEqual([])
})

test('at most three releases, newest first; fewer are all listed', () => {
  const two = text({ ...SPEC, released: RELEASES.slice(-2) }, TODAY)
  expect(two.slice(2, 5)).toEqual(['Released today: 2 (v1.106.1 to v1.106.2):',
    "  15:53  v1.106.2  A card's running review shows its steps in the stage line's ring",
    '  15:33  v1.106.1  Settings: Uninstall at the foot, clear Check and Undo'])
  expect(text({ ...SPEC, released: RELEASES }, 'since 08:00')[2]).toBe(
    'Released since 08:00: 27 (v1.91.0 to v1.106.2); the last three:')                 // --since or --all: from then
  expect(text(SPEC, TODAY).filter((l) => /^  \d\d:\d\d  v/.test(l)).length).toBe(3)
})

test('a parked item asks its question; a proof too long for the line goes on a line of its own', () => {
  const why = 'the check ran twice and both times the same test failed on a clean main, so it is no flake but a real bug'
  const lines = text({ ...SPEC, queue: { ...SPEC.queue!, groom: { when: '', dropped: 0, asks: [{ list: 'queue', title: 'Faster suite', why }] },
    parked: ['Up to 8 workers.'], questions: [{ title: 'Up to 8 workers.', question: 'Read the window that way, or leave it out?' }] },
  tools: { ...SPEC.tools!, waiting: ['A tools item'] } }, TODAY)
  const at = lines.indexOf('Needs your answer')
  expect(lines.slice(at + 1, at + 5)).toEqual([
    '  1. Drop item "Faster suite"?',
    '     The check ran twice and both times the same test failed on a clean main, so it is no flake but…',
    '  2. Parked "Up to 8 workers": Read the window that way, or leave it out?',
    '  3. Parked tools item "A tools item": See work.md.',              // a read with no questions: its title alone
  ])
})

test("a tools item parked as a file in the queue folder is asked about too, its why as its question", () => {
  const parked = { tools: [{ title: 'A parked file', day: '10-24 09:12', why: 'the check failed twice', file: '/t/queue/parked/tools/a.item' },
    { title: 'An old entry', day: '10-20 09:12', why: 'a clash' }] }          // no file: work.md's own entry, said above
  const lines = text({ ...SPEC, parked }, TODAY)
  expect(lines.filter((l) => l.includes('A parked file'))).toEqual(['  3. Parked tools item "A parked file": The check failed twice.'])   // after the other two asks
  expect(lines.join('\n')).not.toContain('An old entry')
})

test('a cut tools item and a Waiting entry whose text file is gone are not asked about', () => {
  const parked = { tools: [{ title: 'A cut file', day: '10-24 09:12', why: 'cut: not needed', file: '/t/queue/parked/tools/c.item' },
    { title: 'A kept file', day: '10-24 09:12', why: 'the check failed', file: '/t/queue/parked/tools/k.item' }] }
  const queue = { ...SPEC.queue!, parked: ['Sorted one', 'Open one'], questions: [{ title: 'Sorted one', question: 'Why?', gone: true },
    { title: 'Open one', question: 'Which?' }] }
  const joined = text({ ...SPEC, queue, parked }, TODAY).join('\n')
  expect(joined).not.toContain('A cut file')
  expect(joined).not.toContain('Sorted one')
  expect(joined).toContain('A kept file')
  expect(joined).toContain('Open one')
})

test("what a parked item asks: its text's last question, else its first sentence", () => {
  const body = '\nWhat waits.\n\n- **Up to 8 workers.** Shipped without it. The app cannot read\n  the window. Read it that way, or leave it'
    + ' out? Say which.\n- **The suite.** *(S · bug)* Builders run no tests. Keep it so.\n1. **Numbered.**\n\nA paragraph.\n  Not its text.\n'
  expect(itemsIn(body)).toEqual([
    { title: 'Up to 8 workers.', question: 'Read it that way, or leave it out?',
      text: 'Shipped without it. The app cannot read the window. Read it that way, or leave it out? Say which.' },
    { title: 'The suite.', question: 'Builders run no tests.', text: '*(S · bug)* Builders run no tests. Keep it so.' },
    { title: 'Numbered.', question: '', text: '' },
  ])
})

test("/progress reads today's releases; the board those since the last look", async () => {
  const log = ['2026-10-06 23:50   released v1.90.0', '2026-10-07 00:00   released v1.91.0', '2026-10-07 09:00   released v1.91.1'].join('\n')
  const world = () => fakeIo({ files: { [STATE + '/queue.log']: log + '\n', [STATE + '/.progress-seen']: '2026-10-07T08:00' } })
  const said = await read(world(), { json: false, peek: true })
  expect([said.data.released?.map((r) => r.tag), text(said.data, said.from)[2]]).toEqual([['v1.91.0', 'v1.91.1'],
    'Released today: 2 (v1.91.0 to v1.91.1):'])
  expect((await read(world(), { json: true, peek: true })).data.released?.map((r) => r.tag)).toEqual(['v1.91.1'])
  const since = await read(world(), { json: false, peek: true, since: '2026-10-06T23:00' })
  expect(text(since.data, since.from)[2]).toBe('Released since yesterday 23:00: 3 (v1.90.0 to v1.91.1):')
  expect((await read(world(), { json: false, peek: true, since: '2026-10-07T00:00' })).from).toBe('since 00:00')   // given: not "today"
})

test('a stop and a pause come first; Build says why it stopped, what failed, the inbox and the watchdog', () => {
  const d: BoardData = { ...STOPPED, tests_job: JOB_OFF, bugs: undefined, testfix: undefined, usage: null, released: [],
    pause: { by: 'you', since: '17:42', waiting_for: [] }, not_applied: [{ time: '2026-10-07 11:00', lane: '', text: 'not queued: x.item: no title' }],
    watchdog: { ...STOPPED.watchdog, running: false, since: ['left for the maintainer: no result line (00:37)'] } }
  const lines = text(d, TODAY)
  expect(lines.slice(lines.indexOf('Running now'))).toEqual([
    'Running now',
    '  Paused  by you since 17:42: no Claude session starts until Resume',
    '  Build   stopped since 00:37: the build session did not finish (on "The tests never show a notif…")',
    '          52 in its list, 1 more in the inbox',
    "          its session's last words: You've hit your weekly limit",
    '          failed: test_pages.Pages.test_uninstall_from_settings: AssertionError: 1 != 0 : its serve…',
    '          inbox at 11:00: not queued: x.item: no title',
    '          watchdog: left for the maintainer: no result line (00:37)',
    '          watchdog: not running (start it with run-queue.sh start)',
    '  Tests   not running: new releases go untested (the watchdog starts it again)',
    '          last: v1.72.2 passed (38 min, yesterday 23:59)',
  ])
  const byYou = text({ ...d, pause: null, runner: { running: false, stopped: null }, stop: { how: 'now', since: '18:02', waits: '', ended: '18:03' } }, TODAY)
  expect(byYou.slice(byYou.indexOf('Running now') + 1, byYou.indexOf('Running now') + 5)).toEqual([
    '  Stop    by you at 18:03: nothing runs',
    '          press Start (or run-queue.sh start) to go on; interrupted items build again',
    '  Build   stopped by you',
    '          52 in its list, 1 more in the inbox',
  ])                                                                          // and no alarm about the watchdog
  expect(byYou.filter((l) => l.includes('watchdog: not running'))).toEqual([])
  const between = text({ ...d, pause: null, failing: [], not_applied: [], runner: { running: true, last: '10:32 rebased on main' },
    watchdog: { ...d.watchdog, running: true, since: [] } }, TODAY)
  expect(between).toContain('  Build   between items · last: 10:32 rebased on main')   // items wait: not "waiting for an item"
})

test('a parked item the groom asks about is said once, as its ask', () => {
  const q = SPEC.queue!
  const lines = text({ ...SPEC, queue: { ...q, groom: { ...q.groom!, asks: [{ list: 'waiting', title: 'Up to 8', why: 'shipped in v1.90.0' }] },
    parked: ['Up to 8 workers.'], questions: [{ title: 'Up to 8 workers.', question: 'Read the window, or leave it out?' }] } }, TODAY)
  expect(lines.slice(lines.indexOf('Needs your answer') + 1, -3)).toEqual(['  1. Drop parked item "Up to 8"? Shipped in v1.90.0.'])
})
