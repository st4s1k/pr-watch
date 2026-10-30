// Usage against the gate (run-queue.sh usage's line and its times, kept a minute or until gate.json changes; gate.json, 0 points
// when there is none; the pace line's start and end), the runners' pause
// (by you, by the health check, a stale health check saying nothing), the fetch of main at most once a minute, and
// Python's round.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { round } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { held, lanePauses, pauseAts, usage } from '../hooks/reader/usage.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const LINE = '18 % of this 5 h window (resets 14:20) · 76 % of the week (resets Mon 12 08:00) · calendar 27 %, 49 points ahead, '
  + 'on pace again about Thu 14:20, no pause from Sun 20:00 (live, from Anthropic)'
const usagePy = (line = LINE) => (argv: string[]) => (argv[0] === TOOLS + '/run-queue.sh' && argv[1] === 'usage' ? 'last 5 h 1.0 M\n' + line + '\n' : '')

test("usage's line in numbers, with the gate's points and times; 0 points when gate.json is not there", async () => {
  const io = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"points": 22, "on": false}' } })
  expect(await usage(io, filesOf(io))).toEqual({ window: 18, window_resets: '14:20', week: 76, week_resets: 'Mon 12 08:00', calendar: 27,
    pace: '49 points ahead', gate_points: 22, gate_mode: 'whole', gate_on: false, gate_keep_day: 8, gate_keep_set: 20, gate_rate: 5,
    gate_start: 5, gate_under: 5, gate_pause_start: 2, gate_corner: 1, gate_free_day: 5, gate_free_hour: 17, gate_budget_set: 40, gate_gap: 5, gate_resume: true, gate_held: false, gate_back: 'Thu 14:20',
    gate_opens: 'Sun 20:00', gate_free: false, estimated: false })
  const none = fakeIo({ now: NOW, runs: usagePy('≈ 5 % of this 5 h window · 40 % of the week') })
  expect(await usage(none, filesOf(none))).toMatchObject({ week: 40, calendar: null, gate_points: 0, gate_on: true, estimated: true,
    gate_back: '', gate_opens: '' })
  const last = fakeIo({ now: NOW, runs: usagePy("5 % of this 5 h window · 98 % of the week · calendar 95 %, 3 % ahead, no pause now (the week's last 12 h)") })
  expect(await usage(last, filesOf(last))).toMatchObject({ gate_free: true, gate_back: '', gate_opens: '' })
  const nothing = fakeIo({ now: NOW, runs: () => '' })
  expect(await usage(nothing, filesOf(nothing))).toBeNull()
})

test('the pace under the calendar reads "to spare", and "behind" in an older state file', async () => {
  const pace = async (said: string) => {
    const io = fakeIo({ now: NOW, runs: usagePy(LINE.replace('49 points ahead', said)) })
    return (await usage(io, filesOf(io)))?.pace
  }
  expect([await pace('2.4 % to spare'), await pace('3 points to spare'), await pace('2.4 % behind'), await pace('3 points behind'), await pace('on pace')])
    .toEqual(['2.4 % to spare', '3 points to spare', '2.4 % behind', '3 points behind', 'on pace'])
})

test("the resume line's gap from gate.json (5 when it says none), and a wait of this week that holds", async () => {
  const at = (gate: string, held?: unknown) => fakeIo({ now: NOW, runs: usagePy(),
    files: { [STATE + '/gate.json']: gate, ...(held ? { [STATE + '/gate-held.json']: JSON.stringify(held) } : {}) } })
  const read = async (io: ReturnType<typeof at>) => { const u = await usage(io, filesOf(io)); return [u?.gate_gap, u?.gate_held] }
  expect(await read(at('{"points": 22, "gap": 8}'))).toEqual([8, false])
  expect(await read(at('{"points": 22, "gap": "x"}'))).toEqual([5, false])
  const week = (days: number) => ({ since: NOW.toISOString(), week_reset: new Date(NOW.getTime() + days * 864e5).toISOString() })
  expect(await read(at('{"points": 22}', week(3)))).toEqual([5, true])
  expect(await read(at('{"points": 22}', week(-4)))).toEqual([5, false])               // last week's wait holds nothing
})

test("gate.json's mode (an older file's words mapped), and the numbers of every choice with their defaults", async () => {
  const at = (gate: string) => fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: gate } })
  const read = async (gate: string) => { const u = await usage(at(gate), filesOf(at(gate))); return [u?.gate_mode, u?.gate_on] }
  expect(await read('{"points": 22, "budget": 40}')).toEqual(['budget', true])
  expect(await read('{"points": 22}')).toEqual(['calendar', true])
  expect(await read('{"points": 22, "on": false, "keep": 20}')).toEqual(['share', false])
  expect(await read('{"points": 22, "on": false}')).toEqual(['whole', false])
  expect(await read('{"mode": "rate", "on": false}')).toEqual(['rate', true])         // a valid mode wins
  expect(await read('{"mode": "x", "on": false}')).toEqual(['whole', false])
  const u = await usage(at('{"mode": "calendar", "budget": 55, "keep": 12, "keep_day": 6, "rate": 9}'), filesOf(at('{}')))
  expect(u).toMatchObject({ gate_budget_set: 55, gate_keep_set: 12, gate_keep_day: 6, gate_rate: 9 })
  expect([u?.gate_budget, u?.gate_keep]).toEqual([undefined, undefined])   // only in their own choice
})

test("the share kept for your own work: workdays a work day left, share its own number; none in the other choices", async () => {
  const CALIBRATION = TOOLS + '/usage/usage-calibration.json'
  const at = (gate: string) => fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: gate,
    [CALIBRATION]: JSON.stringify({ week_reset: '2026-09-28T08:00:00', week_per_pct: 2e6 }) } })
  const read = async (gate: string) => { const u = await usage(at(gate), filesOf(at(gate))); return [u?.gate_keep] }
  expect(await read('{"mode": "share", "keep": 25}')).toEqual([25])
  expect(await read('{"mode": "share"}')).toEqual([20])
  expect(await read('{"mode": "share", "keep": 1.5}')).toEqual([1.5])       // halves survive the read
  expect(await read('{"mode": "workdays", "keep_day": 8}')).toEqual([24])        // Wed, Thu, Fri before the reset's Monday
  expect(await read('{"mode": "workdays", "keep_day": 20}')).toEqual([60])
  expect(await read('{"mode": "workdays", "keep_day": 8, "keep": 5}')).toEqual([24])
  expect(await read('{"mode": "budget", "keep": 20}')).toEqual([undefined])
})

test("the live week's tenths as the gate reads them, when usage says them; the week shown stays whole", async () => {
  const tenths = LINE.replace(' (live', ", 76.4 % with this Mac's use since it reached 76 % (live")
  const io = fakeIo({ now: NOW, runs: usagePy(tenths) })
  expect(await usage(io, filesOf(io))).toMatchObject({ week: 76, week_used: 76.4, gate_opens: 'Sun 20:00', estimated: false })
  const whole = fakeIo({ now: NOW, runs: usagePy() })
  expect((await usage(whole, filesOf(whole)))?.week_used).toBeUndefined()
})

test('the reader takes PR Watch\'s use as a course and as an older usage\'s one number', async () => {
  const take = async (prwatch: unknown) => {
    const series = { points: [[0, 0], [31.7, 67.9]], prwatch, from: 0, opens: 92.86, days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] }
    const io = fakeIo({ now: NOW, runs: (argv: string[]) => (argv.includes('--series') ? JSON.stringify(series) : usagePy()(argv)) })
    return (await usage(io, filesOf(io), true))?.series?.prwatch
  }
  expect(await take([[0, 0], [31.7, 8]])).toEqual([[0, 0], [31.7, 8]])
  expect(await take(8)).toBe(8)
  expect(await take('x')).toBeUndefined()
})

test("the builds' budget from gate.json, their use from usage's words, their course and PR Watch's from the series", async () => {
  const words = LINE.replace(', on pace again', ', builds 36.6 % of their 40 %, on pace again')
  const series = { points: [[0, 0], [31.7, 67.9]], builds: [[0, 0], [31.7, 36.6]], prwatch: [[0, 0], [31.7, 8]], from: 0, opens: 92.86, days: ['Mon', 'Tue',
    'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: '2026-10-12T07:59' }
  const runs = (argv: string[]) => (argv.includes('--series') ? JSON.stringify(series) : usagePy(words)(argv))
  const io = fakeIo({ now: NOW, runs, files: { [STATE + '/gate.json']: '{"points": 35, "budget": 40}' } })
  expect(await usage(io, filesOf(io), true)).toMatchObject({ gate_budget: 40, gate_builds: 36.6, gate_back: 'Thu 14:20', series })
  const pause = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"points": 35, "budget": "x"}' } })
  const u = await usage(pause, filesOf(pause))
  expect([u?.gate_budget, u?.gate_builds]).toEqual([undefined, undefined])   // no budget it can read: the pause line
  const rate = LINE.replace(', on pace again', ', builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00), on pace again')
  const day = fakeIo({ now: NOW, runs: usagePy(rate), files: { [STATE + '/gate.json']: '{"mode": "rate", "rate": 5}' } })
  expect(await usage(day, filesOf(day))).toMatchObject({ gate_mode: 'rate', gate_rate: 5, gate_rate_from: 2, gate_allowed: 4, gate_builds: 5.1 })   // their use from the day's start on
  expect((await usage(io, filesOf(io)))?.gate_rate_from).toBeUndefined()           // only a rate's words
  const auto = LINE.replace(', on pace again', ', builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00, 1.2 % a day), you about 7.6 % a work day, on pace again')
  const learned = fakeIo({ now: NOW, runs: usagePy(auto), files: { [STATE + '/gate.json']: '{"mode": "auto-daily"}',
    [TOOLS + '/usage/usage-calibration.json']: JSON.stringify({ week_reset: '2026-09-28T08:00:00', week_per_pct: 2e6 }) } })
  const got = await usage(learned, filesOf(learned))
  expect(got).toMatchObject({ gate_mode: 'auto-daily', gate_on: true, gate_auto_day: 7.6, gate_auto_rate: 1.2, gate_rate_from: 2, gate_allowed: 4, gate_builds: 5.1 })
  expect(Math.round((got?.gate_keep ?? 0) * 10) / 10).toBe(22.8)                                          // Wed, Thu, Fri before the reset's Monday: 3 × 7.6
  const unread = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"mode": "auto-daily"}' } })
  expect((await usage(unread, filesOf(unread)))?.gate_auto_day).toBeUndefined()      // no auto words yet: none
  const other = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"mode": "share"}',
    [TOOLS + '/usage/usage-workday.json']: '{"date": "2026-10-06", "day": 7.6}' } })
  expect((await usage(other, filesOf(other)))?.gate_auto_day).toBe(7.6)               // not in auto: the last one it learned, for the menu
  const ends = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"mode": "share"}',
    [TOOLS + '/usage/usage-workday.json']: '{"date": "2026-10-06", "day": 7.6, "end": 18.5}' } })
  expect((await usage(ends, filesOf(ends)))?.gate_day_end).toBe(18.5)                // your usual end of day, hours
  expect((await usage(other, filesOf(other)))?.gate_day_end).toBeUndefined()         // none learned: 18:00 where it is read
  const none = fakeIo({ now: NOW, runs: (argv: string[]) => (argv.includes('--series') ? JSON.stringify({ ...series, builds: 'x' }) : usagePy()(argv)) })
  expect((await usage(none, filesOf(none), true))?.series?.builds).toBeUndefined()   // a series from before: no builds
})

test("the curves' numbers from gate.json, each kept in its range; auto (daily)'s pieces of this week, their slopes a day", async () => {
  const CALIBRATION = TOOLS + '/usage/usage-calibration.json'
  const week = { [CALIBRATION]: JSON.stringify({ week_reset: '2026-09-28T08:00:00', week_per_pct: 2e6 }) }
  const rule = '{"mode": "auto", "start": 6, "under": 4, "pause_start": 3, "corner": 99, "free_day": 0, "free_hour": 30}'
  const io = fakeIo({ now: NOW, runs: usagePy(), files: { ...week, [STATE + '/gate.json']: rule } })
  expect(await usage(io, filesOf(io))).toMatchObject({ gate_mode: 'auto', gate_start: 6, gate_under: 4, gate_pause_start: 3, gate_corner: 1,
    gate_free_day: 1, gate_free_hour: 23 })                                         // a corner to 1, a day from Monday, an hour to 23
  expect((await usage(io, filesOf(io)))?.gate_pieces).toBeUndefined()                // only auto (daily) has pieces
  const pieces = (reset: string, start = '2026-10-05T08:00:00') => JSON.stringify({ week_reset: reset, start, pieces: [{ at: '2026-10-05T08:00:00', y0: 1, per_sec: 1 / 86400, day: 8 },
    { at: '2026-10-07T12:00:00', y0: 3, per_sec: 2 / 86400, day: 9 }, { at: 'x', y0: 3, per_sec: 1, day: 9 }] })
  const daily = (reset: string, start?: string) => fakeIo({ now: NOW, runs: usagePy(), files: { ...week, [STATE + '/gate.json']: '{"mode": "auto-daily"}',
    [STATE + '/gate-pieces.json']: pieces(reset, start) } })
  const mine = daily('2026-10-12T08:00:00')
  expect((await usage(mine, filesOf(mine)))?.gate_pieces).toEqual([{ at: '2026-10-05T08:00:00', y0: 1, per_day: 1 }, { at: '2026-10-07T12:00:00', y0: 3, per_day: 2 }])
  const old = daily('2026-10-05T08:00:00')
  expect((await usage(old, filesOf(old)))?.gate_pieces).toBeUndefined()              // pieces of another week
  const refilled = daily('2026-10-12T08:00:00', '2026-10-06T10:00:00')
  expect((await usage(refilled, filesOf(refilled)))?.gate_pieces).toBeUndefined()    // the line started again at a refill: not these
})

test("with a calibration, the pace line: from the week's start, or a refill of this week, to its reset; the read's time", async () => {
  const CALIBRATION = TOOLS + '/usage/usage-calibration.json'
  const week = { [CALIBRATION]: JSON.stringify({ week_reset: '2026-09-28T08:00:00', week_per_pct: 2e6 }) }   // moved on in weeks
  const io = fakeIo({ now: NOW, runs: usagePy(), files: week })
  expect((await usage(io, filesOf(io)))?.pace_line).toEqual({ from: '2026-10-05T08:00:00', to: '2026-10-12T08:00:00', now: '2026-10-07T12:00:00' })
  const refill = fakeIo({ now: NOW, runs: usagePy(), files: { ...week,
    [STATE + '/usage-refill.json']: JSON.stringify({ at: '2026-10-06T09:30:00', week_reset: '2026-10-12T08:00:04' }) } })
  expect((await usage(refill, filesOf(refill)))?.pace_line?.from).toBe('2026-10-06T09:30:00')
  const none = fakeIo({ now: NOW, runs: usagePy() })
  expect((await usage(none, filesOf(none)))?.pace_line).toBeUndefined()
})

test("usage runs at most once a minute: a younger line is kept, an older one or one older than gate.json read again", async () => {
  const kept = STATE + '/.progress-usage'
  const young = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week' }, mtimes: { [kept]: NOW.getTime() - 30000 } })
  expect((await usage(young, filesOf(young)))?.week).toBe(2)
  expect(young.ran).toEqual([])
  const old = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week' }, mtimes: { [kept]: NOW.getTime() - 90000 } })
  expect((await usage(old, filesOf(old)))?.week).toBe(76)
  expect(old.files[kept]).toBe(LINE)
  const moved = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week', [STATE + '/gate.json']: '{"points": 3}' },
    mtimes: { [kept]: NOW.getTime() - 30000, [STATE + '/gate.json']: NOW.getTime() - 10000 } })   // the box wrote after it
  expect((await usage(moved, filesOf(moved)))?.week).toBe(76)
})

test('the pause: by you, by the health check while it is red, and nothing from a health check older than 5 min', async () => {
  const health = (at: string) => JSON.stringify({ at, green: false, failing: ['GitHub'], red_since: '2026-10-07T11:50:00' })
  const you = fakeIo({ now: NOW, files: { [STATE + '/PAUSED']: '2026-10-07T11:30:00\n', [STATE + '/health.json']: health('2026-10-07T11:59:00') } })
  expect(await held(you, filesOf(you))).toEqual({ by: 'you', since: '11:30', waiting_for: ['GitHub'] })
  const red = fakeIo({ now: NOW, files: { [STATE + '/health.json']: health('2026-10-07T11:59:00') } })
  expect(await held(red, filesOf(red))).toEqual({ by: 'network', since: '11:50', waiting_for: ['GitHub'] })
  const stale = fakeIo({ now: NOW, files: { [STATE + '/health.json']: health('2026-10-07T11:50:00') } })
  expect(await held(stale, filesOf(stale))).toBeNull()
})

test('each runner and the tests job paused on its own: state/PAUSED-<lane> and since when; one not there is not paused', async () => {
  const io = fakeIo({ now: NOW, files: { [STATE + '/PAUSED-bugs']: '2026-10-07T11:04:00\n', [STATE + '/PAUSED-tools']: '',
    [STATE + '/PAUSED-tests']: '2026-10-07T03:18:00\n' } })
  expect(await lanePauses(io, filesOf(io))).toEqual({ bugs: '11:04', tools: '12:00', tests: '03:18' })   // no time in it: now
  expect(await lanePauses(fakeIo({ now: NOW }), filesOf(fakeIo({ now: NOW })))).toEqual({})
})

test('holds.json gives the top Pause, each own Pause and each "pause here" mark; the files of before still read', async () => {
  const holds = JSON.stringify({ paused: { all: '2026-10-27T09:15:00', bugs: '2026-10-27T11:04:00', suite: '' }, waiting: { tools: 'x' } })
  const io = fakeIo({ now: NOW, files: { [STATE + '/holds.json']: holds, [STATE + '/lane-bugs.json']: '{"pause-here": " a bug "}' } })
  expect(await held(io, filesOf(io))).toEqual({ by: 'you', since: '09:15', waiting_for: [] })
  expect(await lanePauses(io, filesOf(io))).toEqual({ bugs: '11:04', tests: '12:00' })   // the tests job: its old name, no time: now
  expect(await pauseAts(io, filesOf(io))).toEqual({ bugs: 'a bug' })
  const both = fakeIo({ now: NOW, files: { [STATE + '/holds.json']: holds, [STATE + '/PAUSED-rust']: '2026-10-27T10:00:00\n' } })
  expect(await lanePauses(both, filesOf(both))).toMatchObject({ bugs: '11:04', rust: '10:00' })
})

test("the board fetches pr-watch's main at most once a minute; /progress each time", async () => {
  const fetches = (io: ReturnType<typeof fakeIo>) => io.ran.filter((a) => a.includes('fetch')).length
  const fresh = fakeIo({ now: NOW, files: { [STATE + '/.progress-fetched']: '' }, mtimes: { [STATE + '/.progress-fetched']: NOW.getTime() - 20000 } })
  await read(fresh, { json: true, peek: true })
  expect(fetches(fresh)).toBe(0)
  const stale = fakeIo({ now: NOW, files: { [STATE + '/.progress-fetched']: '' }, mtimes: { [STATE + '/.progress-fetched']: NOW.getTime() - 70000 } })
  await read(stale, { json: true, peek: true })
  expect(fetches(stale)).toBe(1)
  const words = fakeIo({ now: NOW, files: { [STATE + '/.progress-fetched']: '' }, mtimes: { [STATE + '/.progress-fetched']: NOW.getTime() - 20000 } })
  await read(words, { json: false, peek: true })
  expect(fetches(words)).toBe(1)
  expect(words.files[TOOLS + '/state/.progress-seen']).toBeUndefined()      // --peek: the last look as it was
})

test("the window's read (kept) runs no usage and no fetch: it takes the kept lines whatever their age", async () => {
  const kept = STATE + '/.progress-usage'
  const io = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week', [STATE + '/.progress-fetched']: '' },
    mtimes: { [kept]: NOW.getTime() - 90000, [STATE + '/.progress-fetched']: NOW.getTime() - 70000 } })
  const { data } = await read(io, { json: true, peek: true, series: true, kept: true })
  expect(io.ran.filter((a) => a.includes('fetch') || a.includes(TOOLS + '/run-queue.sh'))).toEqual([])
  expect(data.usage?.week).toBe(2)
})

test("Python's round: an exact half to the even one, a near half as binary has it", () => {
  expect([round(2.5), round(3.5), round(0.125, 2), round(2.675, 2), round(1.015, 2), round(9.666, 2)]).toEqual([2, 4, 0.12, 2.67, 1.01, 9.67])
  expect([round(2.5000001), round(17.6250000001, 2)]).toEqual([3, 17.63])   // near a half is no half
})
