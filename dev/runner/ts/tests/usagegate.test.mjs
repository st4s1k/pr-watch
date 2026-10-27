// The usage gate keeps the week on pace (usage/usage.ts --gate): a build starts only while the week used, plus what the
// builds running still spend and its own cost (--running, --cost), is at or under the pace line plus gate.json's points
// (0 by default): room for it; once the week went over that line, only once it is under the resume line, gate.json's
// gap (5 by default) under it, worked out again at every ask from the week's course (replies over time, the calendar
// moving on: nothing remembered); never waits in the last 12 h before the weekly reset, waits at a high % mid-week too,
// and after a refill (the week's % drops, the same reset) the line starts again from it; --series gives the week every
// 15 minutes for the dev board's chart. The budget, share and other modes (usage/budget.ts) too. A temp tools root and
// home, the reading written beside usage.ts, no network (usagekit.mjs): never the live state/.
//   node --test runner/ts/tests/usagegate.test.mjs
import assert from 'node:assert/strict'
import { rmSync } from 'node:fs'
import { test } from 'node:test'
import * as budget from '../../../usage/budget.ts'
import * as curve from '../../../usage/curve.ts'
import { DAY, HOUR, hm, iso, local, read, room, usageCase, write } from './usagekit.mjs'

const held = (c) => c.at('state', 'gate-held.json')

test('under the line a build starts, over it it waits', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the calendar at 50 %
  c.rule({ points: 0 })
  c.reading(49, reset)
  assert.deepEqual(await c.gate(), [0, ''])
  c.reading(55, reset)
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  const back = reset - 7 * DAY + 7 * DAY * 0.55                           // where the line reaches 55 %
  assert.ok(said.includes('55.0 % of the week is used, the calendar is at 50.0 % (5.0 % ahead).'), said)
  assert.ok(said.includes(`Room about ${room(back, c.now)}, no pause from ${hm(reset - 12 * HOUR)}.`), said)
})

test('the pause line starts at 0, so an early week waits where the flat 5 points did not', async (it) => {
  const c = usageCase(it)
  c.rule({ points: 5, resume: false })
  c.reading(2, c.now + 167 * HOUR)                                        // an hour in: the calendar at 0.6 %, the line 1.2 %
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes('Room about '))
  c.reading(2, c.now + 143 * HOUR)                                        // a day in: the line is the calendar + 5 %
  assert.deepEqual(await c.gate(), [0, ''])
})

test('three runners at the line, each with a small build: one starts, the others wait for room', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const start = reset - 7 * DAY
  c.rule({ points: 0, resume: false })                                    // the fit check: the resume line off
  c.reading(49.7, reset)                                                  // room for one 0.2 % build
  assert.deepEqual(await c.gate('--cost', '0.2', '--running', '0'), [0, ''])
  let [rc, said] = await c.gate('--cost', '0.2', '--running', '0.2')      // the second counts the first one's build
  assert.equal(rc, 2)
  assert.ok(said.includes('Build waits for room: 49.7 % of the week is used, the calendar is at 50.0 % (0.3 % to spare).'), said)
  assert.ok(said.includes('The builds running still need about 0.2 % and this one about 0.2 %.'), said)
  assert.ok(said.includes(`Room about ${room(start + (7 * DAY * 50.1) / 100, c.now)}, no pause from`), said)
  ;[rc, said] = await c.gate('--cost', '0.2', '--running', '0.4')         // the third: both builds running
  assert.equal(rc, 2)
  assert.ok(said.includes(`Room about ${room(start + 7 * DAY * 0.503, c.now)}, no pause from`), said)
})

test('a build that fits under the line starts', async (it) => {
  const c = usageCase(it)
  c.rule({ points: 1, resume: false })                                    // the line at 51 %, the fit check
  c.reading(50, c.now + 3.5 * DAY)
  assert.deepEqual(await c.gate('--cost', '0.5', '--running', '0.4'), [0, ''])   // its top at 50.9 %
  assert.equal((await c.gate('--cost', '0.5', '--running', '0.6'))[0], 2)        // at 51.1 %
  assert.equal((await c.gate())[0], 0)                                    // no figures: the week alone
  c.rule({ points: 1 })                                                   // the resume line on: no cost counted
  assert.deepEqual(await c.gate('--cost', '0.5', '--running', '0.6'), [0, ''])
})

test('figures it cannot read count as none, and points still come first', async (it) => {
  const c = usageCase(it)
  c.reading(52.5, c.now + 3.5 * DAY)                                      // no gate.json: the points given, 3
  assert.equal((await c.gate('3', '--cost', 'x', '--running', '-4'))[0], 0)   // read as 0 and 0: 52.5 under 53
  assert.equal((await c.gate('3', '--cost', 'x', '--running', '1'))[0], 0)    // the resume line on: no cost counted
  c.rule({ points: 3, resume: false })
  assert.equal((await c.gate('--cost', 'x', '--running', '1'))[0], 2)         // the fit check: 53.5 over 53
})

test('the points are the slack above the line, and none by default', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  c.reading(55, reset)
  c.rule({ points: 6 })
  assert.equal((await c.gate())[0], 0)
  c.rule({ points: 3 })
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes('(5.0 % ahead, 3 % allowed, 0 % to go on after a pause)'), said)   // waits from now: the resume line
  rmSync(c.at('state', 'gate.json'))                                      // no gate.json: 0 points
  c.reading(51, reset)
  assert.equal((await c.gate())[0], 2)
})

test("the week's last 12 hours never wait", async (it) => {
  const c = usageCase(it)
  c.rule({ points: 0 })
  c.reading(99, c.now + 6 * HOUR)
  assert.deepEqual(await c.gate(), [0, ''])
  assert.deepEqual(await c.gate('--cost', '5', '--running', '5'), [0, ''])   // however big the builds
  assert.ok((await c.run()).out.includes("no pause now (the week's last 12 h)"))
})

test('a high week mid-week still waits; switched off, never', async (it) => {
  const c = usageCase(it)
  c.rule({ points: 15 })                                                  // the old rule: no pause from 85 %
  c.reading(90, c.now + 3.5 * DAY)
  assert.equal((await c.gate())[0], 2)
  c.rule({ points: 15, on: false })
  assert.deepEqual(await c.gate(), [0, ''])
})

test('the line restarts from a refill', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const refill = c.now - 12 * HOUR                                        // the line at 12.5 % now
  write(c.at('state', 'usage-refill.json'), { at: iso(refill), week_reset: iso(reset) })
  c.rule({ points: 0 })
  c.reading(10, reset)
  assert.equal((await c.gate())[0], 0)
  c.reading(20, reset)                                                    // under the week's 50 %, over the refill's line
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes(`Room about ${room(refill + (reset - refill) * 0.2, c.now)}`), said)
  assert.ok((await c.run()).out.includes(`since the refill of ${hm(refill)}`))
  write(c.at('state', 'usage-refill.json'), { at: iso(refill - 7 * DAY), week_reset: iso(reset - 7 * DAY) })   // last week's
  assert.equal((await c.gate())[0], 0)
})

test('a drop with the same reset records a refill; a new week, a wobble or a small dip do not', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const refill = c.at('state', 'usage-refill.json')
  const fetched = async (week, weekReset, lastWeek = 80) => {             // a new reading after the last one at lastWeek %
    write(c.at('usage', 'usage-anchor.json'), { at: iso(c.now - 10 * 60e6), window: 5.0, window_reset: iso(c.now), week: lastWeek, week_reset: iso(reset) })
    assert.equal((await c.fetched(week, weekReset)).week, week)
  }
  await fetched(3, reset + 1e6)                                           // the same reset, give or take a second
  assert.deepEqual(read(refill), { at: iso(c.now), week_reset: iso(reset + 1e6) })
  rmSync(refill)
  await fetched(3, reset + 7 * DAY)                                       // a new week: no refill
  await fetched(81, reset)                                                // the week goes on
  await fetched(79.5, reset)                                              // a point's wobble
  await fetched(38, reset, 40)                                            // a small dip
  assert.equal(c.exists(refill), false)
})

test('after a refill the estimates and the calibration count from it', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const refill = c.now - 12 * HOUR                                        // the line at 12.5 % now
  c.rule({ points: 0 })
  c.replies([c.now - DAY, 100000], [c.now - HOUR, 10000])
  const cal = c.at('usage', 'usage-calibration.json')
  write(cal, { at: iso(c.now), week_reset: iso(reset), window_reset: iso(c.now + HOUR), week_per_pct: 1000, window_per_pct: 1000 })
  assert.equal((await c.gate())[0], 2)                                    // no live numbers: 110 % used, the line at 50 %
  write(c.at('state', 'usage-refill.json'), { at: iso(refill), week_reset: iso(reset) })
  assert.equal((await c.gate())[0], 0)                                    // 10 % since the refill, the line at 12.5 %
  c.reading(10, reset)                                                    // live: the calibration counts from the refill
  await c.run()
  assert.equal(read(cal).week_per_pct, 1000)
})

test('on pace again only before the last 12 hours, else from when no pause', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 13 * HOUR
  c.rule({ points: 0 })
  c.reading(99, reset)                                                    // on pace again 1.7 h before the reset
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(!said.includes('Room about'), said)
  assert.ok(said.includes(`(6.7 % ahead). No pause from ${hm(reset - 12 * HOUR)}.`), said)
})

// The week with its calendar now at `calendar` %, and its use over time: [calendar %, % of the week used] each, as
// replies at those moments (1000 units a %), the live reading their sum; its reset
function week(c, calendar, ...used) {
  const start = c.now - (7 * DAY * calendar) / 100
  c.replies(...used.map(([at, pct]) => [start + (7 * DAY * at) / 100, pct * 1000]))
  c.reading(used.reduce((n, [, pct]) => n + pct, 0), start + 7 * DAY)
  return start + 7 * DAY
}

test('crossed during a build with nobody looking: the next ask waits for the resume line', async (it) => {
  const c = usageCase(it)
  const build = [[30, 20], [33, 20], [36, 17]]                            // a long build: 57 % by the calendar's 36 %
  c.rule({ points: 10, gap: 5 })                                          // pause 10 over the calendar, go on 5 over
  const reset = week(c, 50, ...build)                                     // nobody asked since: the pause line at 60 %
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)                                                     // over the resume line, 55 %: it waits
  const back = reset - 7 * DAY + 7 * DAY * 0.52                           // where the resume line reaches 57 %
  assert.ok(said.includes('57.0 % of the week is used, the calendar is at 50.0 % (7.0 % ahead, 10 % allowed, 5 % to go on after a pause).'), said)
  assert.ok(said.includes(`Room about ${room(back, c.now)}, no pause from`), said)
  assert.ok(c.exists(held(c)))                                            // told to the board
  rmSync(held(c))
  assert.ok((await c.run()).out.includes(`on pace again about ${hm(back)}`))   // the board's minute read: the same
  assert.ok(c.exists(held(c)))
  week(c, 53, ...build)                                                   // later: the resume line at 58 %
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)
  week(c, 53, ...build, [52.5, 2.5])                                      // 59.5 %: over the resume line, under the
  assert.deepEqual(await c.gate(), [0, ''])                               // pause line: a new wait starts only over it
})

test('the pause moved below the use waits until the resume line reaches it', async (it) => {
  const c = usageCase(it)
  const steady = [[20, 20], [40, 20], [48, 13]]                           // 53 % by the calendar's 48 %
  c.rule({ points: 10 })
  week(c, 50, ...steady)
  assert.deepEqual(await c.gate(), [0, ''])                               // never 10 over the calendar
  c.rule({ points: 2 })                                                   // moved below the use: the pause at 52 %, the
  assert.equal((await c.gate())[0], 2)                                    // resume line at the calendar (5 under 2: 0)
  rmSync(held(c))                                                         // nothing remembered
  week(c, 52, ...steady)                                                  // later: under the pause line (54 %), over the
  const [rc, said] = await c.gate()                                       // resume line (52 %)
  assert.equal(rc, 2)
  assert.ok(said.includes('(1.0 % ahead, 2 % allowed, 0 % to go on after a pause).'), said)
  week(c, 53.5, ...steady)                                                // the calendar past 53 %
  assert.deepEqual(await c.gate(), [0, ''])
})

test('the resume line is 5 under by default; switched off, builds go on at the pause line', async (it) => {
  const c = usageCase(it)
  const build = [[30, 20], [33, 20], [36, 17]]                            // 57 % by the calendar's 36 %
  c.rule({ points: 10 })                                                  // no gap given: 5
  week(c, 51.5, ...build)
  assert.equal((await c.gate())[0], 2)                                    // over 56.5 %
  week(c, 52.5, ...build)
  assert.deepEqual(await c.gate(), [0, ''])                               // under 57.5 %
  c.rule({ points: 10, gap: 5, resume: false })                           // the switch off: the pause line now
  week(c, 46, ...build)
  assert.equal((await c.gate())[0], 2)                                    // over 56 %
  assert.ok(c.exists(held(c)))
  week(c, 48, ...build)
  assert.deepEqual(await c.gate(), [0, ''])                               // under 58 %, though over 53 %
  assert.equal(c.exists(held(c)), false)
  c.rule({ points: 10, gap: 5 })                                          // on again: the same course waits
  assert.equal((await c.gate())[0], 2)
})

test("the gate off and the week's last 12 hours never wait, whatever the course", async (it) => {
  const c = usageCase(it)
  c.rule({ points: 10, gap: 5, on: false })
  const reset = week(c, 50, [30, 20], [33, 20], [36, 17])                 // waits with the gate on
  write(held(c), { since: iso(c.now), week_reset: iso(reset) })
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)                                  // the board told
  write(held(c), { since: iso(c.now), week_reset: iso(reset) })
  await c.run()
  assert.equal(c.exists(held(c)), false)                                  // by the minute's read too
  const late = [[60, 80], [90, 19]]                                       // 99 % by the calendar's 90 %
  c.rule({ points: 3 })                                                   // the resume line at the calendar
  week(c, 100 - 13 / 1.68, ...late)                                       // 13 h before the reset: waits
  assert.equal((await c.gate())[0], 2)
  week(c, 100 - 6 / 1.68, ...late)                                        // 6 h before it: never
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)
})

test('after a refill the course and its line start from it', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const refill = c.now - 12 * HOUR                                        // the line from it: 12.5 % now
  write(c.at('state', 'usage-refill.json'), { at: iso(refill), week_reset: iso(reset) })
  c.rule({ points: 10, gap: 5 })
  c.replies([c.now - 2 * DAY, 40000], [c.now - 10 * HOUR, 10000], [c.now - 8 * HOUR, 10000])
  c.reading(20, reset)                                                    // 20 % since the refill: over its line's 14 %
  const [rc, said] = await c.gate()                                       // 8 h ago (from the week's start, 45 %: never)
  assert.equal(rc, 2)                                                     // over the resume line now, 17.5 %
  assert.ok(said.includes('(7.5 % ahead, 10 % allowed, 5 % to go on after a pause)'), said)
  const back = curve.first((at) => budget.pauseAt(curve.calendar(refill, reset, at), 10, 5, {}) >= 20, refill, reset)
  assert.ok(said.includes(`Room about ${room(back, c.now)}`), said)       // the pause line less 5 reaches 20 %
})

test('the series every 15 minutes ends at the week as the board shows it', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the week started 84 h ago
  assert.deepEqual(JSON.parse((await c.run('--series')).out), {})         // no numbers: nothing to draw
  c.reading(40, reset)
  c.replies([c.now - 2 * DAY, 100000], [c.now - 1.5 * HOUR, 300000])
  let got = JSON.parse((await c.run('--series')).out)
  const x = (hours) => Math.round((hours / 168) * 100 * 100) / 100
  const at = new Map(got.points.slice(0, -1).map(([px, y]) => [px, y]))   // by % of the week's time, 15 min apart
  assert.equal(got.points[1][0], x(0.25))
  assert.deepEqual([at.get(0), at.get(x(35)), at.get(x(36))], [0, 0, 10])
  assert.deepEqual([at.get(x(82)), at.get(x(83))], [10, 40])
  assert.deepEqual(got.points.at(-1), [50.0, 40.0])                       // now: the week's 40 %
  assert.deepEqual([got.from, got.opens], [0.0, x(156)])
  assert.deepEqual(got.days, [0, 1, 2, 3, 4, 5, 6].map((d) => new Date((reset - 7 * DAY + d * DAY) / 1000).toLocaleDateString('en-US', { weekday: 'short' })))
  assert.equal(Date.parse(got.start) * 1000, Math.floor((reset - 7 * DAY) / 1000) * 1000)   // the Day view's hours count from it
  write(c.at('state', 'usage-refill.json'), { at: iso(c.now - DAY), week_reset: iso(reset) })
  got = JSON.parse((await c.run('--series')).out)
  assert.equal(got.from, x(60))                                           // after a refill: from it, the replies since
  assert.deepEqual([got.points[0], got.points.at(-1)], [[got.from, 0], [50.0, 40.0]])
})

// A week of 100000 units, 40 % used: the runners' sessions 40000 (a build and its subagent in the clone, a doctor, a
// tools build in its own folder), PR Watch's 20000, the maintainer's own 40000
function weekWithBuilds(c, reset) {
  const [clone, tools, checkout] = ['-Users-x-pr-watch', '-Users-x-pr-watch-tools-wt-runner', '-Users-x-tickets--pr-watch-checkouts--a-1']
  c.runner('b1', c.now - 2 * DAY)
  c.runner('d1', c.now - 2 * DAY, 'doctor')
  c.runner('t1', c.now - DAY)
  c.runner('old', reset - 7 * DAY - 13 * HOUR)                           // named before the week (12 h before it counts)
  c.log(clone, 'b1', [c.now - 2 * DAY, 20000])
  c.log(clone, 'b1/subagents/agent-a', [c.now - DAY, 10000])
  c.log(clone, 'd1', [c.now - DAY, 5000])
  c.log(tools, 't1', [c.now - DAY, 5000])
  c.log(clone, 'me', [c.now - 1.5 * DAY, 30000])                          // the maintainer's own, in the clone too
  c.log(clone, 'old', [c.now - 1.5 * DAY, 10000])
  c.log(checkout, 'p1', [c.now - DAY, 20000])
  c.reading(40, reset)
}

test("the builds' own use is the runners' sessions by their ids, with their agents", async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the week started 84 h ago: now at 50 %
  weekWithBuilds(c, reset)
  const got = JSON.parse((await c.run('--series')).out)
  const x = (hours) => Math.round((hours / 168) * 100 * 100) / 100
  assert.deepEqual([got.builds.length, got.builds[0][0]], [got.points.length, got.points[0][0]])   // at the same x
  let at = new Map(got.builds.slice(0, -1))
  assert.deepEqual([at.get(x(35)), at.get(x(36))], [0, 8])               // the build, 2 days ago
  assert.equal(at.get(x(60)), 16)                                         // its subagent, the doctor, the tools build
  assert.deepEqual([got.builds.at(-1), got.prwatch.at(-1), got.points.at(-1)], [[50.0, 16.0], [50.0, 8.0], [50.0, 40.0]])
  assert.equal(got.prwatch.length, got.points.length)                     // at the same x
  at = new Map(got.prwatch.slice(0, -1))
  assert.deepEqual([at.get(x(35)), at.get(x(60))], [0, 8])                // flat after its one reply
  const said = (await c.run()).out.trim().split('\n').at(-1)
  assert.ok(said.startsWith('builds 16.0 % of the week since '), said)
  assert.ok(said.endsWith("(the runners' own sessions) · PR Watch 8.0 %"), said)
})

// The gate's budget mode (gate.json "budget"; usage/budget.ts): the builds alone, against their own even line

test('the builds wait by their own use against their line, never for the rest', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the calendar at 50 %
  const start = reset - 7 * DAY
  weekWithBuilds(c, reset)
  c.reading(60, reset)                                                    // 10 % ahead: the builds 24 %, PR Watch 12 %
  c.rule({ points: 0 })
  assert.equal((await c.gate())[0], 2)                                    // the pause line holds everyone's use
  c.rule({ points: 0, budget: 50 })                                       // their line at 25 %
  assert.deepEqual(await c.gate(), [0, ''])
  assert.deepEqual(await c.gate('--cost', '0.5', '--running', '0.4'), [0, ''])   // their top at 24.9 %
  let [rc, said] = await c.gate('--cost', '0.5', '--running', '0.6')      // at 25.1 %
  assert.equal(rc, 2)
  assert.ok(said.includes('Build waits for room: the builds used 24 % of the week, their budget line is at 25 % (50 % at the' +
    ' reset). The builds running still need about 0.6 % and this one about 0.5 %.'), said)
  assert.ok(said.includes(`Room about ${room(start + (7 * DAY * 25.1) / 50, c.now)}, no pause from ${hm(reset - 12 * HOUR)}.`), said)
  assert.equal(c.exists(held(c)), false)                                  // the builds' own use is under their line
  c.rule({ points: 0, budget: 40, resume: true })                         // their line at 20 %: they wait, costs or not
  ;[rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes(`the builds used 24 % of the week, their budget line is at 20 % (40 % at the reset). Room about ${room(start + 7 * DAY * 0.6, c.now)}`), said)
  assert.ok(c.exists(held(c)))                                            // told to the board
  assert.ok((await c.run()).out.includes(`builds 24.0 % of their 40 %, on pace again about ${hm(start + 7 * DAY * 0.6)}, no pause from`))
  c.rule({ points: 0, budget: 40, mode: 'whole' })                        // builds never wait: the budget kept, not read
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)
})

test("the builds wait when the week would pass 100 %, and never in its last 12 hours", async (it) => {
  const c = usageCase(it)
  let reset = c.now + 13 * HOUR                                           // the calendar at 92 %: their line at 55 %
  weekWithBuilds(c, reset)
  c.reading(99, reset)                                                    // the builds 39.6 %: under it
  c.rule({ budget: 60 })
  assert.deepEqual(await c.gate('--cost', '0.5', '--running', '0.4'), [0, ''])
  let [rc, said] = await c.gate('--cost', '0.5', '--running', '0.6')      // 100.1 %
  assert.equal(rc, 2)
  assert.ok(said.includes('Build waits for room: 99 % of the week is used, and the builds would take it past 100 %. The ' +
    'builds running still need about 0.6 % and this one about 0.5 %. No pause from'), said)
  c.rule({ budget: 0 })                                                   // no budget at all: waits till the last 12 h
  ;[rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes(`their budget line is at 0 % (0 % at the reset). No pause from ${hm(reset - 12 * HOUR)}`), said)
  reset = c.now + 6 * HOUR
  c.reading(99, reset)
  assert.deepEqual(await c.gate('--cost', '5', '--running', '5'), [0, ''])   // the week's last 12 h: never
})

test("the budget line starts again from a refill and counts the builds since", async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const refill = c.now - 12 * HOUR                                        // their line from it: 40 % of 12/96, 5 % now
  write(c.at('state', 'usage-refill.json'), { at: iso(refill), week_reset: iso(reset) })
  weekWithBuilds(c, reset)                                                // all before the refill
  c.runner('b2', c.now - 7 * HOUR)
  c.log('-Users-x-pr-watch', 'b2', [c.now - 6 * HOUR, 10000])
  c.log('-Users-x-pr-watch', 'me2', [c.now - 8 * HOUR, 10000])
  c.reading(10, reset)                                                    // the builds 5 % since the refill
  c.rule({ budget: 40 })
  assert.deepEqual(await c.gate(), [0, ''])
  const [rc, said] = await c.gate('--cost', '1')
  assert.equal(rc, 2)
  assert.ok(said.includes('the builds used 5 % of the week, their budget line is at 5 % (40 % at the reset). The builds ' +
    `running still need about 0.0 % and this one about 1.0 %. Room about ${room(refill + ((reset - refill) * 6) / 40, c.now)}`), said)
})

test("a wait is worked out again from the builds' own course", async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const start = reset - 7 * DAY
  c.runner('b1', start)
  c.log('-Users-x-pr-watch', 'b1', [start + 7 * DAY * 0.3, 20000])       // 20 % by the calendar's 30 %
  c.log('-Users-x-pr-watch', 'me', [start + 7 * DAY * 0.1, 30000])
  c.reading(50, reset)                                                    // the builds 20 %
  c.rule({ budget: 30 })                                                  // their line at 9 % then, 15 % now: waits since
  assert.equal((await c.gate())[0], 2)
  assert.equal(read(held(c)).since, iso(start + 50.5 * HOUR))             // the course's first step after it (50.4 h)
  c.rule({ budget: 40 })                                                  // their line at 20 % now: under it again
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)
})

// The "share" choice: a share of the week kept for the maintainer's own work (the maintainer, 2026-10-15: "keep an eye
// on the usage, I want at least 20% left for my own use"); no override, no last-12-h exemption

test('a build waits while the week and the builds pass 100 % less the share kept', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the calendar at 50 %: the pause line at 90 %
  c.rule({ mode: 'share', points: 40, keep: 20 })
  c.reading(79, reset)                                                    // 79 + 1.5 over 80
  const [rc, said] = await c.gate('--cost', '1', '--running', '0.5')
  assert.equal(rc, 2)
  assert.ok(said.includes('Build waits for room: 79 % of the week is used; 20 % is kept for your own work. The builds ' +
    'running still need about 0.5 % and this one about 1.0 %.'), said)
  c.reading(77, reset)                                                    // 77 + 1.5 under it
  assert.deepEqual(await c.gate('--cost', '1', '--running', '0.5'), [0, ''])
})

test("the share holds whatever the calendar says, today's override and the last 12 hours too", async (it) => {
  const c = usageCase(it)
  c.reading(79, c.now + 3.5 * DAY)
  c.rule({ mode: 'share', points: 40, on: false, keep: 20 })              // the old switch is not read
  assert.equal((await c.gate('--cost', '1', '--running', '0.5'))[0], 2)
  write(c.at('state', 'gate-override'), new Date(c.now / 1000).toLocaleDateString('sv-SE'))
  assert.equal((await c.gate('--cost', '1', '--running', '0.5'))[0], 2)   // today's override too
  c.reading(79, c.now + 6 * HOUR)                                         // the week's last 12 h too
  assert.equal((await c.gate('--cost', '1', '--running', '0.5'))[0], 2)
})

test('the share is 20 when gate.json has none, and every number stays with its choice', async (it) => {
  const c = usageCase(it)
  c.reading(79, c.now + 3.5 * DAY)
  c.rule({ mode: 'share', keep: 'x' })                                    // not a number: 20
  assert.equal((await c.gate('--cost', '2'))[0], 2)
  c.rule({ mode: 'share', keep: 10, budget: 40, rate: 5, keep_day: 8 })   // the other choices' numbers do not count
  assert.deepEqual(await c.gate('--cost', '2'), [0, ''])
})

// gate.json's "mode": one of whole, workdays, share, calendar, budget, rate (the maintainer, 2026-10-15: "maybe a
// dropdown with usage modes ... put them together somehow beautifully"; usage/budget.ts modeOf)

test("the work days left count today and each work day before the reset's date", () => {
  const reset = local(2026, 10, 19, 8, 0)                                 // a Monday
  const left = (...now) => budget.workdaysLeft(local(...now), reset)
  assert.equal(left(2026, 10, 15, 17, 0), 2)                              // Thu: Thu, Fri
  assert.equal(left(2026, 10, 16, 17, 0), 1)                              // Fri
  assert.equal(left(2026, 10, 17, 9, 0), 0)                               // Sat: Sat and Sun keep 0
  assert.equal(left(2026, 10, 19, 7, 0), 0)                               // Mon before the reset: its date never counts
  assert.equal(budget.workdaysLeft(local(2026, 10, 19, 9, 0), local(2026, 10, 26, 8, 0)), 5)
  const after = (...now) => budget.kept({ mode: 'workdays', keep_day: 8 }, local(...now), reset)
  assert.deepEqual([after(2026, 10, 15, 17, 0), after(2026, 10, 16, 8, 0), after(2026, 10, 17, 8, 0)], [16, 8, 0])
  assert.equal(budget.kept({ mode: 'workdays', keep_day: 8 }, local(2026, 10, 19, 9, 0), local(2026, 10, 26, 8, 0)), 40)
  assert.equal(budget.kept({ mode: 'workdays', keep_day: 20 }, local(2026, 10, 19, 9, 0), local(2026, 10, 26, 8, 0)), 100)
})

test("a work day counts as left only until the end hour", () => {
  const reset = local(2026, 11, 2, 8, 0)                                  // a Monday
  assert.equal(budget.workdaysLeft(local(2026, 10, 27, 17, 0), reset, 18), 4)   // Tue 17:00: Tue, Wed, Thu, Fri
  assert.equal(budget.workdaysLeft(local(2026, 10, 27, 22, 0), reset, 18), 3)   // Tue 22:00: Wed, Thu, Fri
  assert.equal(budget.workdaysLeft(local(2026, 10, 27, 22, 0), reset), 3)       // 18:00 until there is another
  const kept = budget.kept({ mode: 'auto-daily' }, local(2026, 10, 27, 22, 0), reset, 13.9, 18)
  assert.ok(Math.abs(kept - 41.7) < 0.01, `${kept} is not 41.7`)
})

test("the day starts at the reset's hour and minute", () => {
  const reset = local(2026, 10, 26, 8, 0)
  assert.equal(budget.dayStart(local(2026, 10, 21, 17, 30), reset), local(2026, 10, 21, 8, 0))
  assert.equal(budget.dayStart(local(2026, 10, 21, 7, 30), reset), local(2026, 10, 20, 8, 0))
})

test('an old gate.json maps to a mode, and a valid mode wins', () => {
  const mode = budget.modeOf
  assert.deepEqual([mode({ budget: 40 }), mode({ budget: 40, keep: 20 }), mode({ budget: 40, on: false })], ['budget', 'budget', 'budget'])
  assert.deepEqual([mode({}), mode({ points: 5 }), mode({ on: true, keep: 20 })], ['calendar', 'calendar', 'calendar'])
  assert.deepEqual([mode({ on: false, keep: 20 }), mode({ on: false, keep: 20, keep_on: true })], ['share', 'share'])
  assert.deepEqual([mode({ on: false }), mode({ on: false, keep: 20, keep_on: false }), mode({ on: false, keep: 'x' })], ['whole', 'whole', 'whole'])
  assert.deepEqual([mode({ mode: 'rate', on: false }), mode({ mode: 'workdays', budget: 40 })], ['rate', 'workdays'])
  assert.equal(mode({ mode: 'bogus', on: false }), 'whole')               // not a mode: the old file's words
})

test('whole never waits, not even at 99 %', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  c.rule({ mode: 'whole', points: 0 })
  c.reading(99, reset)
  write(held(c), { since: iso(c.now), week_reset: iso(reset) })
  assert.deepEqual(await c.gate('--cost', '5', '--running', '5'), [0, ''])
  assert.equal(c.exists(held(c)), false)
})

test('work days wait when the week is over 100 % less the keep for each work day left', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY
  const kept = Math.min(100, 8 * budget.workdaysLeft(c.now, reset))
  c.rule({ mode: 'workdays', keep_day: 8 })
  c.reading(100 - kept - 0.5, reset)
  const [rc, said] = await c.gate('--cost', '1')
  assert.equal(rc, 2)
  assert.ok(said.includes(`is used; ${kept} % is kept for your own work.`), said)
  c.reading(100 - kept - 2, reset)
  assert.deepEqual(await c.gate('--cost', '1'), [0, ''])
  c.rule({ mode: 'workdays', keep_day: 8, keep: 0, on: false })           // the other numbers and the old switch: nothing
  assert.deepEqual(await c.gate('--cost', '1'), [0, ''])
})

test('the calendar choice is the pause line, and the old switch is not read', async (it) => {
  const c = usageCase(it)
  c.rule({ mode: 'calendar', points: 0, on: false })
  c.reading(55, c.now + 3.5 * DAY)
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes('55.0 % of the week is used, the calendar is at 50.0 % (5.0 % ahead).'), said)
  c.rule({ mode: 'calendar', points: 10, gap: 5, keep: 20, budget: 10 }) // the other choices' numbers do not count
  assert.deepEqual(await c.gate(), [0, ''])
})

test("the budget choice is the builds' own line, 40 without a budget key", async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3.5 * DAY                                         // the calendar at 50 %: their line at 20 %
  weekWithBuilds(c, reset)
  c.reading(60, reset)                                                    // the builds 24 %
  c.rule({ mode: 'budget', on: false })
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes('the builds used 24 % of the week, their budget line is at 20 % (40 % at the reset).'), said)
  c.rule({ mode: 'budget', budget: 50 })
  assert.deepEqual(await c.gate(), [0, ''])
})

// The builds' use: 10000 units two days ago and, with `today`, 20000 three hours ago; the maintainer's 10000; the week
// 50 %, the reset 3.5 days off, so the day starts 12 h ago
function rateWeek(c, today) {
  const reset = c.now + 3.5 * DAY
  c.runner('b1', c.now - 3 * DAY)
  c.log('-Users-x-pr-watch', 'b1', [c.now - 2 * DAY, 10000], ...(today ? [[c.now - 3 * HOUR, 20000]] : []))
  c.log('-Users-x-pr-watch', 'me', [c.now - 1.5 * DAY, today ? 10000 : 30000])
  c.reading(50, reset)
  return reset
}

test("the rate choice waits over the day's line, and not after a quiet day", async (it) => {
  const c = usageCase(it)
  const reset = rateWeek(c, true)                                         // 12.5 % at the day's start, 37.5 % now
  c.rule({ mode: 'rate', rate: 5 })                                       // the line today: 2.5 %, from 12.5 %
  let [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes(`the builds used 25.0 % today; their line is at 2.5 % (5 % a day from 12.5 % at ${new Date(reset / 1000).toTimeString().slice(0, 5)}).`), said)
  assert.ok(c.exists(held(c)))
  ;[rc, said] = await c.gate('--cost', '1')                               // a cost: tomorrow's line starts at their use, so it climbs 1 %
  const end = budget.dayStart(c.now, reset) + 24 * HOUR                   // first: 1 % at 5 % a day is 4.8 h after the day ends
  assert.ok(said.includes(`Room about ${room(end + 4.8 * HOUR, c.now)}, no pause from`), said)
  assert.ok((await c.run()).out.includes('builds 25.0 % of their 2.5 % today (from 12.5 % at '))
  c.rule({ mode: 'rate', rate: 60 })                                      // 30 % a day: they are under it
  assert.deepEqual(await c.gate(), [0, ''])
  assert.equal(c.exists(held(c)), false)
  rateWeek(c, false)                                                      // a quiet day: all before the day's start
  c.rule({ mode: 'rate', rate: 5 })
  assert.deepEqual(await c.gate(), [0, ''])
  c.rule({ mode: 'budget', budget: 5 })                                   // the budget's line would hold them
  assert.equal((await c.gate())[0], 2)
})

test('the pace words of the choices without a line of their own say no builds', async (it) => {
  const c = usageCase(it)
  c.reading(55, c.now + 3.5 * DAY)
  for (const rule of [{ mode: 'whole' }, { mode: 'workdays' }, { mode: 'share' }]) {
    c.rule(rule)
    const said = (await c.run()).out
    assert.ok(said.includes('calendar 50.0 %, 5.0 % ahead'), said)
    assert.ok(!said.split('\n')[1].includes('builds '), said)
  }
})
