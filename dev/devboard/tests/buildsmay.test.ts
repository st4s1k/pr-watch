// "Builds may use …" (components/BuildsMay.tsx; the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put
// them together somehow beautifully", then "yes" to mockups/usage-onemode C): the one row and its eight choices, the menu
// with what each does now, a pick written to gate.json with every number kept, each choice's box writing its own number,
// the work days' now-line, the gap never over the pause points, gate.json and the board's value one for the other, and
// the red line where builds stop.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { CHART_ROWS } from '../hooks/chart.ts'
import { boxFor, snap } from '../hooks/gatefields.ts'
import { gateJson, gateNow, gateOf, keepLine, withGate } from '../hooks/gate.ts'
import { BARE } from '../hooks/gatebox.tsx'
import { asNode, textOf } from '../hooks/layout.ts'
import type { GateMode, Usage, WeekSeries } from '../hooks/model.ts'
import { PALETTES } from '../hooks/palette.ts'
import { dayStart, modeOf, workdayNames, workdaysLeft } from '../hooks/reader/gatemode.ts'
import { weekPixels } from '../hooks/weekchart.ts'
import { CHOICE_LINE, CHOICES } from './fixtures.ts'
import { board, face, find, findAll, GATE, has, must, opened, pick, runs, said, stubs } from './kit.tsx'
import { count } from './pixelcount.ts'

const [WHOLE, WORKDAYS, SHARE, CALENDAR, , RATE, DAILY, AUTO] = CHOICES
const NUMBERS = { budget: 40, keep: 20, keep_day: 8, rate: 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 }                  // every choice's number, as the fixtures keep them
const json = (mode: GateMode) => JSON.stringify({ mode, points: 40, ...NUMBERS })
const state = (d: typeof WHOLE) => said(must(board(d!, 100), 'u-state'))                  // one column: the line whole

test('the row says "Builds may use" and the choice, its dropdown the eight choices, auto first, each with what it does now', async ($, on) => {
  stubs(on, [CALENDAR!])
  const b = board(CALENDAR!, 140)
  expect([said(must(b, 'u-gate')), face(findAll(must(b, 'tb-u-gate-mode'), 'Button')[0]!)]).toEqual(['┇ Builds may use ', 'up to the calendar ▾'])
  const ui = await opened($, 140)
  await ui.press({ key: 'u-gate-mode' })
  const rows = findAll(must(((await ui.drawn()) as unknown) as never, 'dropdown'), 'Button')
  expect(rows.map((r) => String(r.props?.label).replace(/ +/g, ' ').trim())).toEqual([
    'auto 5 % a day at first, then 5 % under the calendar; no limit from Fri 17:00',
    'auto (daily) keeps your 7.6 % a work day, the rest evenly',
    'the whole week they never wait', 'all but my work days 8 % a work day: stop at 84 % now',
    'all but a fixed share 20 % kept: stop at 80 % now', '✓ up to the calendar 40 % ahead at most: pause at 89 %',
    'their own budget 40 % of the week, spread evenly', 'their own rate 5 % a day, no catching up'])
})

test('a pick writes gate.json with the mode and every number of every choice kept', async ($, on) => {
  const { calls, clock } = stubs(on, [WHOLE!])
  const ui = await opened($, 140)
  for (const mode of ['workdays', 'share', 'budget', 'rate', 'calendar', 'auto', 'auto-daily', 'whole'] as const) {
    await pick(ui, 'u-gate-mode', mode)
    await clock.advance(400)
    expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(mode)])
  }
  await pick(ui, 'u-gate-mode', 'workdays')                                  // the card follows at once
  await has(ui, /stays yours/)
})

test('the share kept goes by halves: ▲ from 1 writes keep 1.5, which reads back as 1.5, builds stop at 98.5', async ($, on) => {
  const d = { ...SHARE!, usage: { ...SHARE!.usage!, gate_keep: 1, gate_keep_set: 1 } }
  const { calls, clock } = stubs(on, [d])
  const ui = await opened($, 140)
  await ui.key({ key: 'up', in: 'gate-box' })
  await clock.advance(400)
  const wrote = JSON.parse(calls.writes.at(-1)![1])
  expect(wrote.keep).toBe(1.5)
  const now = gateNow(withGate(d, { ...gateNow(d.usage), keep: wrote.keep })!.usage)
  expect([now.keep, keepLine({ gate_keep: now.keep })]).toEqual([1.5, 98.5])
  await ui.key({ key: 'down', in: 'gate-box' })
  await clock.advance(400)
  expect(JSON.parse(calls.writes.at(-1)![1]).keep).toBe(1)
})

for (const [mode, key, was] of [['workdays', 'keep_day', 9], ['share', 'keep', 20.5], ['calendar', 'points', 41], ['budget', 'budget', 41],
  ['rate', 'rate', 6]] as const) {
  test(`in ${mode} its box writes its own number (${key}), the others kept`, async ($, on) => {
    const d = CHOICES.find((c) => c.usage?.gate_mode === mode)!
    const { calls, clock } = stubs(on, [d])
    const ui = await opened($, 140)
    await ui.key({ key: 'up', in: 'gate-box' })
    await clock.advance(400)
    const wrote = JSON.parse(calls.writes.at(-1)![1])
    expect(wrote).toEqual({ mode, points: key === 'points' ? was : 40, budget: key === 'budget' ? was : 40, keep: key === 'keep' ? was : 20,
      keep_day: key === 'keep_day' ? was : 8, rate: key === 'rate' ? was : 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 })
  })
}

test('the boxes of each choice: the whole week and auto (daily) have none, the calendar four, auto five, the rest one', () => {
  const keys = ['gate-box', 'gap-box', 'pstart-box', 'corner-box', 'start-box', 'under-box', 'freeday-box', 'freehour-box']
  const boxes = (d: typeof WHOLE) => keys.filter((k) => find(must(board(d!, 140), 'w-usage'), k))
  expect(CHOICES.map(boxes)).toEqual([[], ['gate-box'], ['gate-box'], ['gate-box', 'gap-box', 'pstart-box', 'corner-box'], ['gate-box'],
    ['gate-box'], [], ['corner-box', 'start-box', 'under-box', 'freeday-box', 'freehour-box']])
  expect(find(must(board(CALENDAR!, 140), 'w-usage'), 'gap-box')?.props?.props).toEqual({ points: 5, on: true, max: 40, bare: true })
  expect(runs(must(board(CALENDAR!, 140), 'u-gate-gap')).at(-1)).toEqual(['84 %', 'success'])           // "lower to go on: at 84 %"
})

// The maintainer, 2026-10-20, on auto's boxes: "why is everything is percentages": % only for a share, × for the pace,
// none for the corner, the day's name, the hour; each box as wide as ever, its words without the unit
for (const [d, faces] of [[AUTO, { 'start-box': '  5 % ▲▼ ', 'under-box': '  5 % ▲▼ ', 'corner-box': '  1   ▲▼ ', 'freeday-box': 'Fri   ▲▼ ',
  'freehour-box': '17:00 ▲▼ ' }], [CALENDAR, { 'pstart-box': '  2 × ▲▼ ', 'corner-box': '  1   ▲▼ ' }]] as const) {
  test(`in ${d!.usage!.gate_mode} each box shows its own unit: ${Object.values(faces).join('|')}`, async ($, on) => {
    stubs(on, [d!])
    const ui = await opened($, 140)
    const shown: Record<string, string> = {}
    for (const box of Object.keys(faces)) shown[box] = textOf(asNode(await ui.drawn({ in: box })))
    expect(shown).toEqual(faces)
    expect(Object.values(shown).map((f) => f.length)).toEqual(Object.values(faces).map(() => BARE))
  })
}

test("the boxes' words: no unit of their own, the corner's ends named", () => {
  const words = (d: typeof WHOLE, key: string) => said(must(board(d!, 140), key)).trim()
  expect(['u-gate-v', 'u-gate-gap', 'u-gate-3', 'u-gate-4', 'u-gate-5'].map((k) => words(AUTO, k))).toEqual(['a day at first', 'under the calendar',
    'corner: 0 sharp, 1 soft', 'builds free from this day', 'on, no limit'])
  expect([words(CALENDAR, 'u-gate-3'), words(CALENDAR, 'u-gate-4')]).toEqual(["the calendar's pace at first", 'corner: 0 sharp, 1 soft'])
})

for (const [mode, box, key, was] of [['auto', 'start-box', 'start', 6], ['auto', 'under-box', 'under', 6],   ['auto', 'freeday-box', 'free_day', 6], ['auto', 'freehour-box', 'free_hour', 18], ['calendar', 'pstart-box', 'pause_start', 3]] as const) {
  test(`in ${mode} the ${box} writes its own number (${key}), the others kept`, async ($, on) => {
    const d = CHOICES.find((c) => c.usage?.gate_mode === mode)!
    const { calls, clock } = stubs(on, [d])
    const ui = await opened($, 140)
    await ui.key({ key: 'up', in: box })
    await clock.advance(400)
    expect(JSON.parse(calls.writes.at(-1)![1])).toEqual({ mode, points: 40, ...NUMBERS, [key]: was })
  })
}

// The maintainer, 2026-10-20: "the corner goes from 0 to 1, in steps of 0.1": the box tops at 1, ▲ ▼ step a tenth, a
// typed number goes to its tenth, the face shows the tenths
test('the corner box: 0 to 1 in tenths, shown as tenths, a typed number rounded to a tenth', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...CALENDAR!, usage: { ...CALENDAR!.usage!, gate_corner: 0.5 } }])
  const ui = await opened($, 140)
  const face = async () => textOf(asNode(await ui.drawn({ in: 'corner-box' })))
  const wrote = () => JSON.parse(calls.writes.at(-1)![1]).corner
  expect(await face()).toBe('0.5   ▲▼ ')
  await ui.key({ key: 'up', in: 'corner-box' })
  await clock.advance(400)
  expect([wrote(), await face()]).toEqual([0.6, '0.6   ▲▼ '])
  for (let i = 0; i < 6; i++) await ui.key({ key: 'up', in: 'corner-box' })           // over 1: stays at 1
  await clock.advance(400)
  expect([wrote(), await face()]).toEqual([1, '  1   ▲▼ '])
  await ui.key({ key: 'down', in: 'corner-box' })
  await clock.advance(400)
  expect(wrote()).toBe(0.9)
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', in: 'corner-box' })
  for (const key of ['0', '.', '3', 'return']) await ui.key({ key, in: 'corner-box' })
  await clock.advance(400)
  expect(wrote()).toBe(0.3)
  expect([0.3, 0.4]).toContain(snap(0.35, 0.1))                                          // what the box posts goes to its tenth
  expect([snap(0.04, 0.1), snap(7.4, 1), boxFor('corner-box', gateNow(CALENDAR!.usage))?.max]).toEqual([0, 7, 1])
})

test('the free day is never 0: its box on Monday, pressed down, writes nothing; the other days go through', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...AUTO!, usage: { ...AUTO!.usage!, gate_free_day: 1 } }])
  const ui = await opened($, 140)
  await ui.key({ key: 'down', in: 'freeday-box' })
  await clock.advance(400)
  expect(calls.writes).toEqual([])
  await ui.key({ key: 'up', in: 'freeday-box' })                             // 0, then 1: still Monday
  await ui.key({ key: 'up', in: 'freeday-box' })
  await clock.advance(400)
  expect(JSON.parse(calls.writes.at(-1)![1])).toMatchObject({ free_day: 2 })
})

test('the gap never goes over the pause points', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...CALENDAR!, usage: { ...CALENDAR!.usage!, gate_points: 3, gate_gap: 2 } }])
  const ui = await opened($, 140)
  for (let i = 0; i < 4; i++) await ui.key({ key: 'up', in: 'gap-box' })
  await clock.advance(400)
  expect(JSON.parse(calls.writes.at(-1)![1])).toMatchObject({ mode: 'calendar', points: 3, gap: 3 })
})

test('the now-line: the work days left and where builds stop; they wait now in red past it; none left', () => {
  expect(state(WORKDAYS!)).toBe('  Thu, Fri left: 16 % stays yours · builds stop at 84 %')
  expect(state(SHARE!)).toBe('  builds stop at 80 % of the week')
  expect(state(WHOLE!)).toBe('  builds never wait')
  const past = (d: typeof WHOLE) => ({ ...d!, usage: { ...d!.usage!, week: 85 } })
  expect(state(past(WORKDAYS!))).toBe('  Thu, Fri left: 16 % stays yours · builds stop at 84 % · they wait now')
  expect(runs(must(board(past(SHARE!), 100), 'u-state')).at(-1)).toEqual(['they wait now', 'error'])
  expect(runs(must(board(WORKDAYS!, 100), 'u-state')).at(-1)?.[1]).not.toBe('error')
  const weekend = { ...WORKDAYS!, usage: { ...WORKDAYS!.usage!, gate_keep: 0, pace_line: { ...CHOICE_LINE, now: '2026-10-17T09:00:00' } } }
  expect(state(weekend)).toBe('  no work day left · builds may use it all')
  expect(state(CALENDAR!)).toBe('  pause 89 %')
  expect(state(RATE!)).toMatch(/^ {2}builds used 2 % today · their line now: 2 % · /)
})

test('auto (daily) has no box and says what stays yours and what builds get', () => {
  const state = (d: typeof WHOLE) => said(must(board(d!, 400), 'u-state'))                  // wide: the line whole
  expect(state(DAILY!)).toBe('  you use about 7.6 % a work day · Thu, Fri left: 15 % stays yours · builds get 5 % until Mon 07:59, evenly')
  expect(state({ ...DAILY!, usage: { ...DAILY!.usage!, gate_auto_rate: 0 } })).toBe(
    '  you use about 7.6 % a work day · Thu, Fri left: 15 % stays yours · builds wait until Mon 07:59')
  expect(runs(must(board({ ...DAILY!, usage: { ...DAILY!.usage!, gate_auto_rate: 0 } }, 400), 'u-state')).at(-1)).toEqual(['builds wait until Mon 07:59', 'error'])
  const none = { ...DAILY!, usage: { ...DAILY!.usage!, week: 85 } }               // 85 + 15.2 kept is past 100: nothing is left
  expect(state(none)).toMatch(/ · builds wait until Mon 07:59$/)
  const weekend = { ...DAILY!, usage: { ...DAILY!.usage!, gate_keep: 0, pace_line: { ...CHOICE_LINE, now: '2026-10-17T09:00:00' } } }
  expect(state(weekend)).toMatch(/ · no work day left · builds get 20 % until Mon 07:59, evenly$/)
  expect(state({ ...DAILY!, usage: { ...DAILY!.usage!, gate_auto_day: undefined } })).toMatch(/^ {2}Thu, Fri left/)
  const waits = (u: Partial<Usage>) => gateOf({ ...DAILY!.usage!, gate_builds: 20, ...u } as Usage).waits
  expect([waits({ week: 50 }), waits({ week: 85 }), waits({ week: 85, gate_free: true }), waits({ week: 50, gate_builds: 30 })])
    .toEqual([false, true, true, true])                                          // past the share kept, or over their line: the last 12 h no exemption
  expect([DAILY!.usage!.gate_mode, ['gate-box', 'gap-box'].filter((k) => find(must(board(DAILY!, 140), 'w-usage'), k))]).toEqual(['auto-daily', []])
})

test("auto's now-line: its line now and where the builds are free; they wait in red over it; free, no limit until the reset", () => {
  const state = (d: typeof WHOLE) => said(must(board(d!, 400), 'u-state'))
  expect(state(AUTO!)).toBe("  builds' line 43.2 % now · no limit from Fri 17:00")                 // Thu 17:00: the calendar 48.2 % less 5
  expect(state({ ...AUTO!, usage: { ...AUTO!.usage!, gate_free_day: 6, gate_free_hour: 9 } })).toMatch(/ · no limit from Sat 09:00$/)
  const over = { ...AUTO!, usage: { ...AUTO!.usage!, gate_builds: 50 } }
  expect(state(over)).toBe("  builds' line 43.2 % now · no limit from Fri 17:00 · they wait now")
  expect(runs(must(board(over, 400), 'u-state')).at(-1)).toEqual(['they wait now', 'error'])
  const free = { ...AUTO!, usage: { ...AUTO!.usage!, gate_builds: 50, pace_line: { ...CHOICE_LINE, now: '2026-10-16T18:00:00' } } }
  expect(state(free)).toBe('  no limit until Mon 07:59')                                           // from Fri 17:00 the line is 100 %
  expect(gateOf(free.usage! as Usage).waits).toBe(false)
})

test('the work days: today and each work day before the reset date; the day starts at the reset hour', () => {
  const reset = new Date(2026, 9, 19, 8, 0)                                  // a Monday
  const left = (...now: number[]) => workdaysLeft(new Date(2026, 9, now[0]!, now[1]!), reset)
  expect([left(15, 17), left(16, 17), left(17, 9), left(18, 9), left(19, 7)]).toEqual([2, 1, 0, 0, 0])
  expect(workdaysLeft(new Date(2026, 9, 19, 9), new Date(2026, 9, 26, 8))).toBe(5)
  expect(workdayNames(new Date(2026, 9, 15, 17), reset)).toBe('Thu, Fri')
  const week = new Date(2026, 10, 2, 8)                                      // the next Monday: Tue 27 Oct is in its week
  const tue = (hour: number) => new Date(2026, 9, 27, hour)
  expect([workdaysLeft(tue(17), week, 18), workdaysLeft(tue(22), week, 18)]).toEqual([4, 3])   // today counts until its end hour
  const at = (s: number) => workdaysLeft(new Date(2026, 9, 27, 17, 31, s), week, 17.5225)   // an end hour that is not whole minutes
  expect([at(20), at(21)]).toEqual([4, 3])
  expect(workdayNames(tue(22), week, 18)).toBe('Wed, Thu, Fri')
  expect(dayStart(new Date(2026, 9, 21, 17, 30), new Date(2026, 9, 26, 8, 0))).toEqual(new Date(2026, 9, 21, 8, 0))
  expect(dayStart(new Date(2026, 9, 21, 7, 30), new Date(2026, 9, 26, 8, 0))).toEqual(new Date(2026, 9, 20, 8, 0))
  expect([modeOf({ budget: 40 }), modeOf({ points: 5 }), modeOf({ on: false, keep: 20 }), modeOf({ on: false }), modeOf({ mode: 'rate', on: false })])
    .toEqual(['budget', 'calendar', 'share', 'whole', 'rate'])
})

test("gate.json and the board's value one for the other: every choice, every number", () => {
  for (const d of CHOICES) {
    const u = d.usage!
    const value = gateNow(u)
    expect(JSON.parse(gateJson(value))).toEqual({ mode: u.gate_mode, points: 40, ...NUMBERS })
    expect(gateNow(withGate(d, { ...value, keep: 33, rate: 7 })!.usage)).toEqual({ ...value, keep: 33, rate: 7 })
  }
  expect(gateJson({ ...gateNow(WHOLE!.usage), gap: 8 })).toBe(JSON.stringify({ mode: 'whole', points: 40, gap: 8, ...NUMBERS }))
  expect(JSON.parse(gateJson(gateNow({ ...CALENDAR!.usage!, gate_resume: false })))).not.toHaveProperty('resume')   // the box has no switch for it: a write puts it back on
  expect(withGate(CALENDAR!, gateNow({ ...CALENDAR!.usage!, gate_resume: false }))!.usage!.gate_resume).toBe(true)
})

test('the red line where builds stop: in work days and a fixed share, none in the whole week', () => {
  const week: WeekSeries = { points: [0, 0, 0, 1, 4, 7, 10].map((y, k) => [k * (100 / 168), y] as [number, number]), from: 0, opens: 92.86,
    days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'], start: new Date(2026, 9, 12, 7, 59).toISOString() }
  const P = PALETTES.dark
  const red = (d: typeof WHOLE) => count(weekPixels(week, { ...d!.usage!, series: week, week: 10, calendar: 4 } as Usage, P, 96, CHART_ROWS), P.error, true)
  const [whole, workdays, share] = [red(WHOLE!), red(WORKDAYS!), red(SHARE!)]
  expect([workdays - whole > 50, share - whole > 50]).toEqual([true, true])
  expect([keepLine(WHOLE!.usage!), keepLine(WORKDAYS!.usage!), keepLine(SHARE!.usage!)]).toEqual([null, 84, 80])
})
