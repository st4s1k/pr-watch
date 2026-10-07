// Usage against the gate (usage.py's line, kept a minute; gate.json, 15 points when there is none), the runners' pause
// (by you, by the health check, a stale health check saying nothing), the fetch of main at most once a minute, and
// Python's round.
import { expect, test } from 'claude-code/testing'
import { round } from '../hooks/reader/clock.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { held, usage } from '../hooks/reader/usage.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const LINE = '18 % of this 5 h window (resets 14:20) · 76 % of the week (resets Mon 12 08:00) · calendar 27 %, 49 points ahead'
const usagePy = (line = LINE) => (argv: string[]) => (argv[0] === '/usr/bin/python3' ? 'last 5 h 1.0 M\n' + line + '\n' : '')

test("usage.py's line in numbers, with the gate's points; 15 points when gate.json is not there", async () => {
  const io = fakeIo({ now: NOW, runs: usagePy(), files: { [STATE + '/gate.json']: '{"points": 22, "on": false}' } })
  expect(await usage(io, filesOf(io))).toEqual({ window: 18, window_resets: '14:20', week: 76, week_resets: 'Mon 12 08:00', calendar: 27,
    pace: '49 points ahead', gate_points: 22, gate_on: false, gate_open_from_used: 78, estimated: false })
  const none = fakeIo({ now: NOW, runs: usagePy('≈ 5 % of this 5 h window · 40 % of the week') })
  expect(await usage(none, filesOf(none))).toMatchObject({ week: 40, calendar: null, gate_points: 15, gate_on: true, estimated: true })
  const nothing = fakeIo({ now: NOW, runs: () => '' })
  expect(await usage(nothing, filesOf(nothing))).toBeNull()
})

test("usage.py runs at most once a minute: a younger line is kept, an older one read again", async () => {
  const kept = STATE + '/.progress-usage'
  const young = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week' }, mtimes: { [kept]: NOW.getTime() - 30000 } })
  expect((await usage(young, filesOf(young)))?.week).toBe(2)
  expect(young.ran).toEqual([])
  const old = fakeIo({ now: NOW, runs: usagePy(), files: { [kept]: '1 % of this 5 h window · 2 % of the week' }, mtimes: { [kept]: NOW.getTime() - 90000 } })
  expect((await usage(old, filesOf(old)))?.week).toBe(76)
  expect(old.files[kept]).toBe(LINE)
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

test("Python's round: an exact half to the even one, a near half as binary has it", () => {
  expect([round(2.5), round(3.5), round(0.125, 2), round(2.675, 2), round(1.015, 2), round(9.666, 2)]).toEqual([2, 4, 0.12, 2.67, 1.01, 9.67])
  expect([round(2.5000001), round(17.6250000001, 2)]).toEqual([3, 17.63])   // near a half is no half
})
