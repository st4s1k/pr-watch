// The live week's tenths (usage/tenths.ts; the maintainer, 2026-10-13: "can the extrapolated pause line time be more
// accurate?"): Anthropic's week is a whole %; each live reading keeps when that whole % last went up, and the gate and
// the series add what this Mac used since then over the calibration's units per %, at most x.9; the plain run's % stays
// whole; with no rise seen or no calibration, the whole % as before. A temp folder (usagekit.mjs): never the live state/.
//   node --test runner/ts/tests/usagetenths.test.mjs
import assert from 'node:assert/strict'
import { chmodSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { weekNow } from '../../../usage/reading.ts'
import { finer, risen } from '../../../usage/tenths.ts'
import { DAY, HOUR, iso, MINUTE, read, usageCase, write } from './usagekit.mjs'

const calibrate = (c, perPct = 1000) => write(c.at('usage', 'usage-calibration.json'), { at: iso(c.now), week_reset: iso(c.now + DAY),
  window_reset: iso(c.now + HOUR), week_per_pct: perPct, window_per_pct: perPct })
const last = async (c) => (await weekNow(c.world(), c.now))[0]

test('a live 37 that was 36 an hour ago, with 0.4 used since, reads 37.4 for the gate and the series', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 7 * DAY * (1 - 0.372)                             // the calendar at 37.2 %
  const hourAgo = { at: iso(c.now - HOUR), to: 37 }
  c.rule({ points: 0 })
  calibrate(c)
  c.replies([c.now - 3 * HOUR, 5000], [c.now - 30 * MINUTE, 400])
  c.reading(37, reset)                                                    // no rise seen yet: 37.0, under the line
  assert.deepEqual([await last(c), (await c.gate())[0]], [37.0, 0])
  c.reading(37, reset, { rose: hourAgo })                                 // 400 units since 36 → 37: 0.4 %
  assert.equal(await last(c), 37.4)
  const [rc, said] = await c.gate()
  assert.equal(rc, 2)
  assert.ok(said.includes('Build waits for room: 37.4 % of the week is used, the calendar is at 37.2 % (0.2 % ahead)'), said)
  const out = (await c.run()).out                                         // the % shown stays whole; the pace as the gate's
  assert.ok(out.includes(' 37 % of the week (resets'), out)
  assert.ok(out.includes('calendar 37.2 %, 0.2 % ahead, on pace again about'), out)
  assert.ok(out.includes(", 37.4 % with this Mac's use since it reached 37 % (live, from Anthropic)"), out)
})

test('the pace words add up from the two numbers shown, with one decimal', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 7 * DAY * (1 - 0.166)                             // the calendar at 16.6 %
  c.rule({ points: 0 })
  calibrate(c)
  c.replies([c.now - 30 * MINUTE, 900])                                   // 0.9 % since it went up to 18
  c.reading(18, reset, { rose: { at: iso(c.now - HOUR), to: 18 } })
  assert.ok((await c.run()).out.includes('calendar 16.6 %, 2.3 % ahead, on pace again about'))
})

test("when the live numbers cannot be read, the last reading's tenths stay", async (it) => {
  const c = usageCase(it)
  calibrate(c)
  c.replies([c.now - 50 * MINUTE, 400], [c.now - 5 * MINUTE, 100])
  write(c.at('usage', 'usage-anchor.json'), { at: iso(c.now - 10 * MINUTE), window: 5.0, window_reset: iso(c.now),   // read 10 min ago,
    week: 37.0, week_reset: iso(c.now + 3 * DAY), rose: { at: iso(c.now - HOUR), to: 37 } })                     // 37 % since an hour ago
  assert.equal(await last(c), 37.5)                                       // 37.4 then, 0.1 since: no live reading
})

test('units past a whole percent stop at x.9', async (it) => {
  const c = usageCase(it)
  calibrate(c)
  c.replies([c.now - 30 * MINUTE, 2000])                                  // 2 % since it went up to 37
  c.reading(37, c.now + 3 * DAY, { rose: { at: iso(c.now - HOUR), to: 37 } })
  assert.equal(await last(c), 37.9)
  assert.equal(finer(37.0, { to: 37 }, 899, 1000), 37.9)
  assert.equal(finer(37.0, { to: 37 }, 349, 1000), 37.3)                  // to one decimal
})

test('no rise seen, a rise to another percent, or no calibration keep the whole percent', async (it) => {
  const c = usageCase(it)
  c.replies([c.now - 30 * MINUTE, 400])
  const rose = { at: iso(c.now - HOUR), to: 37 }
  c.reading(37, c.now + 3 * DAY, { rose })
  assert.equal(await last(c), 37.0)                                       // no calibration
  calibrate(c)
  c.reading(37, c.now + 3 * DAY, { rose: { ...rose, to: 36 } })
  assert.equal(await last(c), 37.0)                                       // it went up to 36, not to this 37
  assert.equal(finer(37.0, null, 400, 1000), 37.0)
  assert.equal(finer(100, { to: 100 }, 900, 1000), 100)                   // at the limit: use since is on the API credit
  assert.equal(finer(37.5, { to: 37 }, 400, 1000), 37.5)                  // a % that is not whole: as it is
})

test('each reading keeps when the whole percent last went up', (it) => {
  const now = usageCase(it).now
  const up = (was, week, before, seen, rose = null) => risen(was, week, now + before * MINUTE, now + seen * MINUTE, rose)
  const first = up(36, 37, -5, 0)                                         // 5 min apart: about halfway
  assert.deepEqual(first, { at: iso(now - 2.5 * MINUTE), to: 37 })
  assert.equal(up(37, 37, 0, 5, first), first)                            // still 37
  const late = up(37, 38, 5, 65, first)                                   // an hour apart: when it was seen
  assert.deepEqual(late, { at: iso(now + 65 * MINUTE), to: 38 })
  assert.equal(up(38, 0, 65, 70, late), null)                             // a new week, a refill
})

test('live keeps the rise in the reading and starts afresh in a new week', async (it) => {
  const c = usageCase(it)
  const reset = c.now + 3 * DAY
  const anchor = c.at('usage', 'usage-anchor.json')
  write(anchor, { at: iso(c.now - 4 * MINUTE), window: 5.0, window_reset: iso(c.now), week: 36.0, week_reset: iso(reset) })
  const rose = { at: iso(c.now - 2 * MINUTE), to: 37 }                    // up since the reading 4 min before
  assert.deepEqual((await c.fetched(37, reset)).rose, rose)
  assert.deepEqual(read(anchor).rose, rose)
  assert.equal((await c.fetched(37, reset + 7 * DAY)).rose, null)         // the same 37 % in a new week: none
})

test('logs it cannot read leave the whole percent', { skip: process.getuid?.() === 0 && 'runs as root: root reads a file with no read rights' }, async (it) => {
  const c = usageCase(it)
  const reset = c.now + 7 * DAY * (1 - 0.372)                             // the calendar at 37.2 %
  c.rule({ points: 0 })
  calibrate(c)
  c.replies([c.now - 30 * MINUTE, 400])
  c.reading(37, reset, { rose: { at: iso(c.now - HOUR), to: 37 } })
  const log = join(c.d, '.claude', 'projects', 'x', 's.jsonl')
  chmodSync(log, 0)                                                       // the temp folder goes with it all the same
  assert.deepEqual(await c.gate(), [0, ''])                               // 37 %, under the line: no failure, no wait
})
