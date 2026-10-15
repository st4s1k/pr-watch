// The share of the week kept for your own work (gate.json "keep"; the maintainer, 2026-10-15: "keep an eye on the
// usage, I want at least 20% left for my own use"): gate.json written with it, its box and switch, its row on the Usage
// card in both of the gate's modes and with the gate off, and its red line at 100 % less it on the week's chart and
// the Day view.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS } from '../hooks/chart.ts'
import { dayPixels } from '../hooks/daychart.ts'
import { dayOf, HOUR } from '../hooks/dayview.ts'
import { gateJson, gateNow, keepLine, type GateValue } from '../hooks/gate.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES } from '../hooks/palette.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { RUNNING, SHIPPING } from './fixtures.ts'
import { board, GATE, has, opened, stubs } from './kit.tsx'
import { count } from './pixelcount.ts'
import { cardRows } from './screen.ts'

const P = PALETTES.dark
const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
// Six hours in: 10 % used, the gate off (no other red on either chart)
const WEEK: WeekSeries = { points: [0, 0, 0, 1, 4, 7, 10].map((y, k) => [k * HOUR, y]), from: 0, opens: 156 * HOUR, days: DAYS,
  start: new Date(2026, 9, 12, 7, 59).toISOString() }
const U: Usage = { ...SHIPPING.usage!, week: 10, calendar: 4, pace: '6 % ahead', gate_points: 25, gate_on: false, series: WEEK }
const DRAWN: Usage = { ...RUNNING.usage!, week: 44, calendar: 28, pace: '16 % ahead', gate_points: 25, gate_opens: 'Sun 19:59' }
const rows = (u: Usage) => cardRows(board({ ...SHIPPING, usage: u }, 100), 'usage')

test('gate.json: the keep once set, its switch only when off; the line at 100 % less it, none when off', () => {
  const was: GateValue = { points: 5, on: true, gap: 5, resume: true, budget: null, keep: null, keepOn: true }
  expect([gateJson(was), gateJson({ ...was, keep: 20 }), gateJson({ ...was, keep: 20, keepOn: false })])
    .toEqual(['{"points":5}', '{"points":5,"keep":20}', '{"points":5,"keep":20,"keep_on":false}'])
  expect([keepLine({ gate_keep: 20 }), keepLine({ gate_keep: 20, gate_keep_on: false }), keepLine({})]).toEqual([80, null, null])
  expect(gateNow({ ...DRAWN, gate_keep: 25, gate_keep_on: false })).toMatchObject({ keep: 25, keepOn: false })
})

test('the keep box: its switch and share written to gate.json, kept when the gate moves', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'keep-box' }))?.type).toBe('Client')
  await has(ui, 'builds may use the whole week')                                    // none yet: 20 shown, off
  await ui.key({ key: ' ', in: 'keep-box' })
  await has(ui, 'builds stop at 80 % of the week')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":5,"keep":20}'])
  await ui.key({ key: 'up', in: 'keep-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":5,"keep":21}'])
  await ui.key({ key: 'up', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":6,"keep":21}'])
  await ui.key({ key: ' ', in: 'keep-box' })                                       // its switch: the share kept
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":6,"keep":21,"keep_on":false}'])
})

test('the keep row: where builds stop, that they wait once the week is past it; in budget mode and with the gate off too', () => {
  const row = (u: Usage) => rows(u).find((r) => /keep/.test(r))
  expect(row({ ...DRAWN, gate_keep: 20 })).toMatch(/^┇ +keep +builds stop at 80 % of the week$/)
  expect(row({ ...DRAWN, week: 85, gate_keep: 20 })).toMatch(/builds stop at 80 % of the week · they wait now$/)
  expect(row({ ...DRAWN, gate_keep: 20, gate_keep_on: false })).toMatch(/^┇ +keep +builds may use the whole week$/)
  expect(row({ ...DRAWN, gate_keep: 30, gate_budget: 40 })).toMatch(/builds stop at 70 % of the week$/)
  expect(row({ ...DRAWN, gate_keep: 20, gate_on: false })).toMatch(/builds stop at 80 % of the week$/)
})

test('the red keep line on the week chart and the Day view; none without a keep', () => {
  const kept = { ...U, gate_keep: 20 }
  const red = (u: Usage) => count(weekPixels(WEEK, u, P, 96, CHART_ROWS), P.error, true)   // the run-out's upright too
  expect([red(kept) - red(U) > 50, red({ ...kept, gate_keep_on: false }) - red(U)]).toEqual([true, 0])
  const day = dayOf(WEEK, kept)!
  expect([day.keep, dayOf(WEEK, { ...kept, gate_keep_on: false })!.keep]).toEqual([80, null])
  const tone = P.success
  expect([count(dayPixels({ ...day, keep: null }, tone, P, 96, CHART_ROWS), P.error),
    count(dayPixels(day, tone, P, 96, CHART_ROWS), P.error, true) > 50]).toEqual([0, true])
})
