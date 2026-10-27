// The "auto (daily)" choice of "Builds may use" (gate.json "mode": "auto-daily"; usage/workday.ts, usage/budget.ts; the
// maintainer, 2026-10-15: "is there an auto mode as well that calculates how much to distribute in percentages", then
// "yes"): it learns the maintainer's work day from the last 4 weeks, keeps that for each work day left, and gives the
// builds the rest on an even line to the reset, kept in pieces (usage/pieces.ts); and "auto", the builds' curve
// (usage/curve.ts). A temp tools root and home (usagekit.mjs): never the live ones.
//   node --test runner/ts/tests/usageauto.test.mjs
import assert from 'node:assert/strict'
import { statSync } from 'node:fs'
import { test } from 'node:test'
import * as budget from '../../../usage/budget.ts'
import * as pieces from '../../../usage/pieces.ts'
import { main } from '../../../usage/usage.ts'
import { DAY, HOUR, iso, local, read, usageCase, write } from './usagekit.mjs'

const PR_WATCH_PROJECT = '-Users-x-tickets--pr-watch-checkouts--a-1'
const today = (c) => new Date(c.now / 1000).toLocaleDateString('sv-SE')   // YYYY-MM-DD, this Mac's
const close = (a, b, places = 6) => assert.ok(Math.abs(a - b) < 0.5 * 10 ** -places, `${a} is not ${b}`)

// Noon this Mac's time, `back` days before today
const noon = (c, back) => {
  const d = new Date(c.now / 1000)
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() - back, 12).getTime() * 1000
}
const workday = (at) => new Date(at / 1000).getDay() >= 1 && new Date(at / 1000).getDay() <= 5

// auto's gate once, with a live week: the day it learned, as usage/usage-workday.json keeps it
async function learn(c) {
  c.reading(50, c.now + 3.5 * DAY)
  assert.ok([0, 2].includes((await c.gate())[0]))
  return read(c.at('usage', 'usage-workday.json'))
}

test("the work day is your own and PR Watch's, Mon to Fri, over 4 weeks", async (it) => {
  const c = usageCase(it)
  write(c.at('usage', 'usage-calibration.json'), { week_per_pct: 10000.0 })   // 10000 units: 1 %
  c.rule({ mode: 'auto-daily' })
  const weekday = [2, 3, 4, 5, 6, 7, 8].find((b) => workday(noon(c, b)))
  const own = Array.from({ length: 28 }, (_, i) => [noon(c, i + 1), workday(noon(c, i + 1)) ? 10000 : 50000])   // 28 whole days
  const mine = own.filter(([at]) => at !== noon(c, weekday))
  c.log('-Users-x-pr-watch', 'me', ...mine, [noon(c, 29), 90000], [c.now, 90000])   // too old, and today
  c.log(PR_WATCH_PROJECT, 'p1', [noon(c, weekday), 10000])
  c.runner('r1', c.now - 5 * DAY)
  c.log('-Users-x-pr-watch', 'r1', [noon(c, weekday), 90000])            // a runner's: left out
  const learned = await learn(c)
  assert.equal(learned.date, today(c))
  close(learned.day, 1.0)                                                 // 20 work days, 1 % each
  const other = Array.from({ length: 28 }, (_, i) => i + 1).find((b) => b !== weekday && workday(noon(c, b)))
  c.log('-Users-x-pr-watch', 'me', ...mine, [noon(c, other), 10000])
  close((await learn(c)).day, 1.0)                                        // the same day: the file
  write(c.at('usage', 'usage-workday.json'), { date: '2000-01-01', day: 9.0 })
  assert.ok((await learn(c)).day > 1.0)                                   // another day: again
})

test('with no calibration there is no learned day, only the end of day', async (it) => {
  const c = usageCase(it)
  c.rule({ mode: 'auto-daily' })
  c.log('-Users-x-pr-watch', 'me', [noon(c, [2, 3, 4, 5, 6].find((b) => workday(noon(c, b)))), 10000])   // a work day's reply
  c.reading(50, c.now + 3.5 * DAY)
  await c.gate()
  assert.equal(read(c.at('usage', 'usage-workday.json')).day, null)       // the end is kept, so the logs are read once a day
})

test('auto keeps the work day times the work days left', () => {
  const reset = local(2026, 10, 19, 8, 0)                                 // a Monday
  const kept = (...now) => budget.kept({ mode: 'auto-daily' }, local(...now), reset, 7.6)
  close(kept(2026, 10, 15, 17, 0), 15.2)                                  // Thu: Thu, Fri
  assert.equal(kept(2026, 10, 17, 9, 0), 0)                               // Sat
  assert.equal(kept(2026, 10, 19, 7, 0), 0)                               // the reset's own Monday never counts
  assert.equal(budget.kept({ mode: 'auto-daily' }, local(2026, 10, 15, 17, 0), reset), 16)   // no day yet: 8
  assert.equal(budget.kept({ mode: 'auto-daily' }, local(2026, 10, 19, 9, 0), local(2026, 10, 26, 8, 0), 30), 100)
})

test("auto's line is what is left, spread evenly to the reset", () => {
  const [reset, at] = [local(2026, 10, 26, 8, 0), local(2026, 10, 22, 17, 0)]   // Thu 17:00: the day began Thu 08:00
  const walk = [[local(2026, 10, 21, 12, 0), 3.0], [local(2026, 10, 22, 7, 0), 4.0], [local(2026, 10, 22, 12, 0), 6.0]]
  const week = [[local(2026, 10, 21, 12, 0), 20.0], [local(2026, 10, 22, 7, 0), 30.0], [local(2026, 10, 22, 12, 0), 35.0]]
  const d0 = local(2026, 10, 22, 8, 0)
  const line = budget.autoLine(7.5, walk, week, at, reset)                // kept: Thu, Fri: 15 %
  assert.deepEqual([line.at0, line.y0, line.end], [d0, 4.0, local(2026, 10, 23, 8, 0)])
  close((line.perSec * (reset - d0)) / 1e6, 100 - 30 - 15)
  const maker = budget.lineMaker('auto-daily', { mode: 'auto-daily' }, walk, d0, reset, week, 7.5)
  assert.deepEqual(maker(at), line)
  const full = budget.autoLine(7.5, walk, [[local(2026, 10, 22, 7, 0), 90.0]], at, reset)
  assert.equal(full.perSec, 0)                                            // nothing left: not under 0
  assert.equal(budget.autoLine(7.5, walk, week, reset + 2 * 60e6, reset).perSec, 0)   // past the reset
})

test('a gate asks for the top the kept share leaves', () => {
  const g = budget.gate(10.0, 85.0, { at0: local(2026, 10, 22, 8, 0), y0: 10.0, perSec: 0.0, end: null }, local(2026, 10, 22, 9, 0),
    local(2026, 10, 26, 8, 0), 0.0, 80)
  assert.ok(g.full)
})

// The builds 20 % (20000 units two days ago), the maintainer's own 30 % (1.5 days ago), the week at `used` %, and the
// work day learned as 1 % (so the share kept is 5 % at most, on any weekday)
function autoWeek(c, reset, used) {
  c.runner('b1', c.now - 3 * DAY)
  c.log('-Users-x-pr-watch', 'b1', [c.now - 2 * DAY, 20000])
  c.log('-Users-x-pr-watch', 'me', [c.now - 1.5 * DAY, 30000])
  write(c.at('usage', 'usage-workday.json'), { date: today(c), day: 1.0 })
  c.reading(used, reset)
  c.rule({ mode: 'auto-daily' })
}

test('auto waits over its line, and says until the reset when nothing is left', async (it) => {
  const c = usageCase(it)
  let reset = c.now + 3.5 * DAY
  autoWeek(c, reset, 50)
  assert.deepEqual(await c.gate(), [0, ''])                               // the builds are under their line
  let [rc, said] = await c.gate('--cost', '14')                           // their line is under 32 %: 20 + 14 is over
  assert.equal(rc, 2)
  assert.ok(said.includes('their line is at '), said)
  assert.ok(said.includes('% a day: what is left over the time to the reset'), said)
  assert.ok(!said.includes('lifts it for today'), said)                   // no override
  write(c.at('state', 'gate-override'), today(c) + '\n')
  assert.equal((await c.gate('--cost', '14'))[0], 2)                      // today's override does not lift it
  reset = c.now + 6 * HOUR                                                // the week's last 12 h: still waits
  autoWeek(c, reset, 100)
  ;[rc, said] = await c.gate('--cost', '1')                               // a cost: at exactly 100 % with none, the week is not over
  assert.equal(rc, 2)
  assert.ok(said.includes('nothing is left for the builds this week'), said)
  assert.ok(said.includes(`builds wait until ${new Date(reset / 1000).toLocaleDateString('en-US', { weekday: 'short' })} ${new Date(reset / 1000).toTimeString().slice(0, 5)}.`), said)
})

test('auto is the pace words with the day it keeps', async (it) => {
  const c = usageCase(it)
  autoWeek(c, c.now + 3.5 * DAY, 50)
  const said = (await c.run()).out
  assert.ok(said.includes(' % a day), you about 1.0 % a work day'), said)
  assert.ok(!said.split('\n')[1].includes('no pause'), said)
})

test('the pace words give no room time when the kept share is the reason', async (it) => {
  const c = usageCase(it)
  autoWeek(c, c.now + 3.5 * DAY, 99)                                      // past 100 % less what is kept, on any weekday
  assert.ok(!(await c.run()).out.split('\n')[1].includes('on pace again'))
})

// Auto (daily)'s line in pieces: a recalculation starts a piece from where the line stands, the past never moves
const RESET = local(2026, 10, 26, 8, 0)                                   // a Monday
const piece = (at, y0, perSec, day) => pieces.piece(at, null, y0, perSec, day)

test('a work day change at noon keeps the line before it and starts the new slope from the line there', () => {
  const [thu8, midday] = [local(2026, 10, 22, 8, 0), local(2026, 10, 22, 12, 0)]
  const first = piece(thu8, 4.0, 0.001, 1.0)
  const week = [[local(2026, 10, 22, 7, 0), 30.0], [midday, 35.0]]
  const made = pieces.update([first], [], week, midday, RESET, 2.0)
  assert.equal(made[0], first)                                            // the past stays
  const fresh = made[1]
  assert.deepEqual([fresh.at, fresh.day], [midday, 2.0])
  close(fresh.y0, 4.0 + 0.001 * 4 * 3600)                                 // the line's value at noon
  const kept = budget.kept({ mode: 'auto-daily' }, midday, RESET, 2.0)    // Thu, Fri: 4 %
  close((fresh.perSec * (RESET - midday)) / 1e6, 100 - 35 - kept)
  const lineFor = pieces.lineFor(made, RESET)
  assert.deepEqual(lineFor(local(2026, 10, 22, 11, 0)), { at0: thu8, y0: 4.0, perSec: 0.001, end: midday, zone: null })
  assert.equal(lineFor(local(2026, 10, 22, 13, 0)).at0, midday)
  assert.ok(pieces.same(pieces.update(made, [], week, midday, RESET, 2.0), made))   // nothing new: the same
})

test("a day start missed gets its own piece from the builds' use then", () => {
  const [wed8, thu8] = [local(2026, 10, 21, 8, 0), local(2026, 10, 22, 8, 0)]
  const walk = [[local(2026, 10, 22, 1, 0), 6.0]]
  const week = [[local(2026, 10, 22, 1, 0), 20.0]]
  const made = pieces.update([piece(wed8, 1.0, 0.001, 1.0)], walk, week, local(2026, 10, 22, 10, 0), RESET, 1.0)
  assert.deepEqual(made.map((p) => p.at), [wed8, thu8])
  assert.equal(made[1].y0, 6.0)                                           // the builds' own use at the day's start
  const first = pieces.update([], walk, week, local(2026, 10, 22, 10, 0), RESET, 1.0)
  assert.deepEqual(first.map((p) => p.at), [thu8])                        // no pieces yet: this day's
})

test('before the first piece the line is flat, and another week starts fresh', () => {
  const thu8 = local(2026, 10, 22, 8, 0)
  const line = pieces.lineFor([piece(thu8, 4.0, 0.001, 1.0)], RESET)(local(2026, 10, 21, 12, 0))
  assert.deepEqual([line.y0, line.perSec], [4.0, 0.0])
  const start = RESET - 7 * DAY
  const text = pieces.text(RESET, start, [piece(thu8, 4.0, 0.001, 1.0)])
  assert.equal(pieces.load(text, RESET, start)[0].at, thu8)
  assert.deepEqual(pieces.load(text, RESET + 7 * DAY, start), [])        // a new week's reset
  assert.deepEqual(pieces.load(text, RESET, local(2026, 10, 22, 10, 0)), [])   // a refill: the line starts again
  assert.deepEqual(pieces.load(null, RESET, start), [])
})

test('the gate keeps the pieces in a state file and writes it only when a piece is new', async (it) => {
  const c = usageCase(it)
  c.runner('b1', c.now - 3 * DAY)
  write(c.at('usage', 'usage-workday.json'), { date: today(c), day: 1.0 })
  c.reading(50, c.now + 3.5 * DAY)
  c.rule({ mode: 'auto-daily' })
  const path = c.at('state', 'gate-pieces.json')
  assert.equal((await c.gate())[0], 0)
  const kept = read(path)
  assert.equal(kept.pieces.length, 1)
  const old = statSync(path, { bigint: true }).mtimeNs
  await c.gate()
  assert.equal(statSync(path, { bigint: true }).mtimeNs, old)             // the same pieces: not written again
  write(c.at('usage', 'usage-workday.json'), { date: today(c), day: 2.0 })
  await c.gate()
  const two = read(path).pieces
  assert.equal(two.length, 2)                                             // the day changed: a piece from now on
  assert.deepEqual(two[0], kept.pieces[0])                                // the first one as it was
  assert.equal(two[1].day, 2.0)
})

// The pieces file through the gate: a refill starts it again; a read that failed adds nothing to it
function piecesGate(c) {
  const reset = c.now + 3.5 * DAY
  c.runner('b1', c.now - 3 * DAY)
  write(c.at('usage', 'usage-workday.json'), { date: today(c), day: 1.0 })
  c.reading(50, reset)
  c.rule({ mode: 'auto-daily' })
  return reset
}

test('a refill starts the pieces again', async (it) => {
  const c = usageCase(it)
  const reset = piecesGate(c)
  const path = c.at('state', 'gate-pieces.json')
  write(path, { week_reset: iso(reset), start: iso(reset - 7 * DAY), pieces: [{ at: iso(c.now - 3 * HOUR), y0: 18.0, per_sec: 0.0001, day: 1.0 }] })
  const refill = c.now - HOUR
  write(c.at('state', 'usage-refill.json'), { at: iso(refill), week_reset: iso(reset) })
  await c.gate()
  const kept = read(path)
  assert.equal(kept.start, iso(refill))
  assert.ok(!kept.pieces.map((p) => p.y0).includes(18.0))                 // last week's piece did not carry over
})

test('a read that failed makes no piece and leaves the file', async (it) => {
  const c = usageCase(it)
  const reset = piecesGate(c)
  const path = c.at('state', 'gate-pieces.json')
  write(path, { week_reset: iso(reset), start: iso(reset - 7 * DAY), pieces: [{ at: iso(c.now - 30 * HOUR), y0: 18.0, per_sec: 0.0001, day: 1.0 }] })
  const before = statSync(path, { bigint: true }).mtimeNs
  const gone = () => { throw Object.assign(new Error('a log went while read'), { code: 'ENOENT' }) }
  assert.equal(await main(['--gate'], { ...c.world(), logs: gone }), 0)
  assert.equal(statSync(path, { bigint: true }).mtimeNs, before)          // no day's piece made from nothing
})

// gate.json's "auto": the builds' curve (usage/curve.ts), no pieces file. The week at 50 %, the builds 20 % of it (20000
// units two days ago), the maintainer's 30 %
function curveWeek(c, reset, rule = {}) {
  c.reading(50, reset)
  c.rule({ mode: 'auto', ...rule })
  c.runner('b1', c.now - 3 * DAY)
  c.log('-Users-x-pr-watch', 'b1', [c.now - 2 * DAY, 20000])
  c.log('-Users-x-pr-watch', 'me', [c.now - 1.5 * DAY, 30000])
}

test('a gate.json saying auto gets the curve and its words', async (it) => {
  const c = usageCase(it)
  curveWeek(c, c.now + 3.5 * DAY)                                         // the calendar at 50 %, the line near 45 %
  assert.deepEqual(await c.gate(), [0, ''])                               // the builds 20 %: under the line
  const said = (await c.run()).out.split('\n')[1]
  assert.match(said, /builds 20\.0 % of their 4\d\.\d % \(5\.0 % under the calendar\)/)
  assert.ok(!said.includes('no pause'), said)
  assert.equal(c.exists(c.at('state', 'gate-pieces.json')), false)
})

test('the builds wait over the curve, say so, and run free from the free hour', async (it) => {
  const c = usageCase(it)
  curveWeek(c, c.now + 3.5 * DAY)
  let [rc, said] = await c.gate('--cost', '30')                           // 20 + 30 over the line (45 %), the week under 100 %
  assert.equal(rc, 2)
  assert.ok(said.includes('their line is at 45.0 % (5.0 % under the calendar)'), said)
  assert.ok(said.includes('Room about'), said)
  const t = new Date(c.now / 1000)
  const free = new Date(t.getFullYear(), t.getMonth(), t.getDate(), t.getHours() - 1)   // free since an hour ago
  c.rule({ mode: 'auto', free_day: free.getDay() || 7, free_hour: free.getHours() })
  assert.deepEqual(await c.gate('--cost', '30'), [0, ''])
  assert.ok((await c.run()).out.includes('they have no limit until'))
  ;[rc, said] = await c.gate('--cost', '60')                              // the week itself is still 100 %
  assert.equal(rc, 2)
  assert.ok(said.includes('past 100 %'), said)
})

// The usual end of day (the maintainer, 2026-10-27: "yes, queue it, drop at my usual end of day"): where 90 % of each
// work day's own use is done, averaged
test("the usual end of day: where 90 % of each work day's own use is done, averaged", async (it) => {
  const c = usageCase(it)
  const [root, ids] = ['/r', new Set(['run1'])]
  const row = (day, hour, units, name = 'me') => ({ at: local(2026, 10, day, hour), units, output: 0, path: `/r/proj/${name}.jsonl` })
  const day = (d, last) => [row(d, 9, 40), row(d, last - 1, 40), row(d, last, 10), row(d, last + 1, 5), row(d, last + 2, 5)]   // 90 % done at `last`
  const rows = [...day(19, 17), ...day(20, 18), ...day(21, 19)]                                          // Mon, Tue, Wed
  const now = local(2026, 10, 27, 10)
  const { endHour } = await import('../../../usage/workday.ts')
  assert.equal(endHour(rows, root, ids, now), 18)
  const noise = [row(20, 23, 500, 'run1'), row(24, 23, 500)]                                              // a runner's, a Saturday's
  assert.equal(endHour([...rows, ...noise], root, ids, now), 18)
  assert.equal(endHour([], root, ids, now), null)
  assert.equal(endHour(noise, root, ids, now), null)
})

test('learned() keeps the end beside the day; a file without an end gives 18:00', async (it) => {
  const { learned } = await import('../../../usage/workday.ts')
  const now = local(2026, 10, 27, 10)
  let text = null
  assert.deepEqual(learned(now, null, () => ({ day: 1.5, end: 17.5 }), (t) => { text = t }), { day: 1.5, end: 17.5 })
  assert.deepEqual(JSON.parse(text), { date: '2026-10-27', day: 1.5, end: 17.5 })
  assert.deepEqual(learned(now, text, () => assert.fail('the file is today\'s'), () => {}), { day: 1.5, end: 17.5 })
  const old = JSON.stringify({ date: '2026-10-27', day: 1.5 })
  assert.deepEqual(learned(now, old, () => assert.fail('the file is today\'s'), () => {}), { day: 1.5, end: 18 })
  assert.deepEqual(learned(now, null, () => ({ day: null, end: 18.25 }), (t) => { text = t }), { day: null, end: 18.25 })   // no day to learn: the end is kept
  assert.deepEqual(learned(now, text, () => assert.fail('the file is today\'s'), () => {}), { day: null, end: 18.25 })
})
