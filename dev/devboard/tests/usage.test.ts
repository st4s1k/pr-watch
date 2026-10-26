// Usage and its gate: the box's presses written to gate.json (once, the latest, never stepping back; every choice's
// numbers kept), the week's bar with its marks (no off stretch: the gate keeps the week on pace to its end), the lines
// under it and the calm Gate row's words (on pace, how far ahead and when builds go on, from when no pause). The
// "Builds may use" row and its choices: buildsmay.test.ts.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { calm, gateWords, paceWords, Usage } from '../hooks/components/Usage.tsx'
import { roomOf } from '../hooks/dayroom.ts'
import { BARE, DOWN, NUMBER } from '../hooks/gatebox.tsx'
import { inFlow, type Node } from '../hooks/layout.ts'
import type { BoardData, Usage as Usage_, WeekSeries } from '../hooks/model.ts'
import { usageShape, usageText, weekTone } from '../hooks/usagebar.ts'
import { FLAT, RUNNING, SHIPPING } from './fixtures.ts'
import { fitParts } from '../hooks/text.ts'
import { board, drawPart, face, find, findAll, fits, GATE, has, must, opened, runs, said, stubs, texts } from './kit.tsx'
import { cardRows } from './screen.ts'

const BOX = ' '.repeat(2 + BARE)                      // a narrow card's box, a Client: blank in the drawn text, from column 2
const BOXES = ' '.repeat(15 + BARE)                   // a wide card's: under the dropdown's column
const STEP = DOWN - NUMBER                            // ▼'s column in the bare box
// gate.json as the board writes it in the calendar's choice: every choice's number kept
const json = (points: number, more: object = {}) => JSON.stringify({ mode: 'calendar', points, ...more, budget: 40, keep: 20, keep_day: 8, rate: 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 })
const GATE_ROW = ['┇ Builds may use', '  up to the calendar ▾']    // the row in a narrow card: the dropdown under the words
// The gate mode's dropdown as it reads shut, lifted over its line
const modeFace = (b: Node) => face(findAll(must(b, 'tb-u-gate-mode'), 'Button')[0]!)

test('the gate box: ▲ ▼, the arrow keys and typed digits change it, gate.json is written whole and the card follows', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'gate-box' }))?.type).toBe('Client')
  await has(ui, 'no pause from Sun 20:00')
  await has(ui, 'pause 45 %')
  await ui.key({ key: 'up', in: 'gate-box' })
  await has(ui, 'pause 46 %')                                               // at once
  expect(calls.writes).toEqual([])                                                  // the write a moment later
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', json(6)]])
  expect(calls.runs.filter((a) => a[0] === '/bin/mv')).toEqual([['/bin/mv', '-f', GATE + '.tmp', GATE]])
  await has(ui, 'pause 46 %')
  await ui.pointer({ type: 'down', x: STEP, y: 0, button: 'left', in: 'gate-box' })
  await ui.pointer({ type: 'down', x: STEP, y: 0, button: 'left', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.length).toBe(2)                                               // two presses, one write
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(4)])
  for (const k of ['2', '0', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(20)])
  await has(ui, 'pause 60 %')
  for (const k of ['9', '9', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(50)])     // 50 at most
  expect(calls.status.at(-1)).toMatch(/week 20 %$/)
})

test("the gap box: the gap under the pause points, kept when the points move, never over them", async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  await has(ui, /^40 %$/)                                  // 5 points, the gap 5: at the calendar
  await ui.key({ key: 'down', in: 'gap-box' })
  await has(ui, /^41 %$/)
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(5, { gap: 4 })])
  await ui.key({ key: 'up', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(6, { gap: 4 })])         // the resume line moves with it
  await has(ui, /^42 %$/)
  for (const k of ['up', 'up', 'up', 'up']) await ui.key({ key: k, in: 'gap-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(6, { gap: 6 })])         // at most the pause points
  const off = board({ ...SHIPPING, usage: { ...DRAWN, gate_resume: false } }, 100)  // an older file's resume switch off: the pause line
  expect(cardRows(off, 'usage')).toContain(BOXES + 'lower to go on: at 53 %')
})

test("the week's tone while a wait holds: red over the resume line, though under the pause line", () => {
  const u = { ...DRAWN, pace: '22 % ahead' }                                       // 25 points, the resume line at 20
  expect([weekTone(u), weekTone({ ...u, gate_held: true })]).toEqual(['warning', 'error'])
})

test('the gate box: ten fast presses end where they should, and a late read with the old gate never steps it back', async ($, on) => {
  // progress.py answers with gate.json as it is when the read runs: 50 until a write lands, then what was written
  const at = (points: number): BoardData => ({ ...RUNNING, usage: { ...RUNNING.usage!, gate_points: points, calendar: 45 } })   // 45: its pause line is the calendar plus the points, under twice the calendar
  const { calls, clock } = stubs(on, (c) => at(c.writes.length ? JSON.parse(c.writes.at(-1)![1]).points : 50))
  const ui = await opened($, 140)
  const shown = async () => Number(((await ui.find({ key: 'gate-box' }))?.props.props as { points: number }).points)
  const seen = []
  for (let i = 0; i < 10; i++) {
    await ui.pointer({ type: 'down', x: STEP, y: 0, button: 'left', in: 'gate-box' })
    if (i === 4) await $.command.run({ command: 'devboard', args: '' } as never)   // a read mid-run: it says 50
    await clock.advance(50)
    seen.push(await shown())
  }
  expect(seen).toEqual([49, 48, 47, 46, 45, 44, 43, 42, 41, 40])                    // never a step back
  await has(ui, 'pause 85 %')
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', json(40)]])                  // one write, the last value
  await clock.advance(5000)                                                          // a read after the write: 40
  expect(await shown()).toBe(40)
  await has(ui, 'pause 85 %')
})

test('the gate box: a press while a slow read runs, after the write before it landed, never steps it back', async ($, on) => {
  // the maintainer, 2026-10-13: "the arrows when I click up or down on the gate quickly" lag and go back. A read takes
  // 3 s (usage.py runs again after gate.json changed) and says gate.json as it was when it started
  const at = (points: number): BoardData => ({ ...RUNNING, usage: { ...RUNNING.usage!, gate_points: points, calendar: 11 } })
  const { clock } = stubs(on, (c) => at(c.writes.length ? JSON.parse(c.writes.at(-1)![1]).points : 50), { slowRead: 3000 })
  const ui = await opened($, 140)
  const shown = async () => Number(((await ui.find({ key: 'gate-box' }))?.props.props as { points: number }).points)
  await clock.advance(4000)                                                           // the first reads end: 50
  await ui.pointer({ type: 'down', x: STEP, y: 0, button: 'left', in: 'gate-box' })   // 49, written 300 ms later
  const seen = []
  for (let t = 0; t < 120; t++) {                                                      // a read starts at 5 s and says 49
    if (t === 30) await ui.pointer({ type: 'down', x: STEP, y: 0, button: 'left', in: 'gate-box' })   // 48 while it runs
    await clock.advance(100)
    seen.push(await shown())
  }
  expect(seen.slice(seen.indexOf(48))).toEqual(seen.slice(seen.indexOf(48)).map(() => 48))   // never back to 49
})

test('the gate box: a write that fails says so, and the next read shows the gate as it is', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { mv: 'Permission denied' })
  const ui = await opened($, 140)
  await ui.key({ key: 'down', in: 'gate-box' })
  await has(ui, 'pause 44 %')                                               // at once, before the write
  await clock.advance(400)
  expect(calls.toasts).toEqual(['Could not save the gate: Permission denied'])
  await clock.advance(5000)                                                          // the next read: 5, as on disk
  await has(ui, 'pause 45 %')
})

test('the whole week: builds never wait, no pause mark, no "no pause" line', () => {
  const u = { ...RUNNING.usage!, week: 20, calendar: 40, gate_points: 15, gate_mode: 'whole' as const, gate_on: false }
  expect(usageShape(u, 100).map((c) => c.role).filter((r) => /mark/.test(r))).toEqual([])        // no pause mark
  const card = lines(u, 47)
  expect(card.slice(-2)).toEqual(['┇ Builds may use the whole week ▾', '  builds never wait'])
  expect(card.join('\n')).not.toMatch(/pause \d+ %|no pause from/)
  expect(gateWords(u, 99)).toBe('builds never wait')
})

test('the gate\'s words: on pace, or how far ahead and when builds go on, and from when no pause; the words give, the box stays', () => {
  const u = { ...RUNNING.usage!, week: 45, calendar: 40, pace: '5.0 % ahead', gate_points: 0, gate_back: 'Thu 14:20', gate_opens: 'Sun 20:00' }
  expect(gateWords(u, 99)).toBe('5.0 % ahead · builds go on about Thu 14:20 · no pause from Sun 20:00')
  expect(gateWords(u, 45)).toBe('5.0 % ahead · builds go on about Thu 14:20')
  expect(gateWords(u, 20)).toBe('5.0 % ahead')
  expect(gateWords(u, 5)).toBe('')
  expect(gateWords({ ...u, gate_back: '' }, 99)).toBe('5.0 % ahead · no pause from Sun 20:00')   // the last 12 h come first
  expect(gateWords({ ...u, week: 38, pace: '2 % to spare' }, 99)).toBe('on pace · no pause from Sun 20:00')
  expect(gateWords({ ...u, week: 42, pace: '2 % ahead', gate_points: 3 }, 99)).toBe('2.0 % ahead (3 % allowed) · no pause from Sun 20:00')
  expect(gateWords({ ...u, gate_free: true }, 99)).toBe("no pause in the week's last 12 h")
  const b = board({ ...SHIPPING, usage: u }, 160)
  expect(said(must(b, 'u-week'))).toBe('Week            45.0 % · 5.0 % ahead')
  expect(said(must(b, 'u-gate'))).toBe('┇ Builds may use ')                       // the one row: the dropdown after the words
  expect(modeFace(b)).toBe('up to the calendar ▾')
  expect(said(must(b, 'u-state'))).toBe('  pause 40 % · builds go on about Thu 14:20')   // builds wait: when they go on (usage.py's time)
  expect(said(must(b, 'u-free'))).toBe('no pause from Sun 20:00')
  expect(said(must(board({ ...SHIPPING, usage: { ...u, gate_points: 10 } }, 160), 'u-state'))).toBe('  pause 50 %')   // not waiting
  expect(find(b, 'u-back')).toBeUndefined()                                        // no line of its own
})

test("while builds wait, the week's hours give when they go on and how long till then; without them usage.py's time", () => {
  const series: WeekSeries = { points: [[0, 0], [5, 10], [15, 40], [24.69, 61.9]], from: 0, opens: 92.86, days: [], start: '2026-10-12T07:59' }
  const u = { ...RUNNING.usage!, ...FLAT, week: 61, calendar: 25, pace: '37.0 % ahead', gate_points: 30, gate_back: 'Wed 23:10', gate_opens: 'Sun 19:59', series }
  expect(gateWords(u, 99)).toBe('37.0 % ahead · builds go on about Wed 22:00, in about 21 h · no pause from Sun 19:59')   // the zig-zag's
  expect(gateWords({ ...u, series: undefined }, 99)).toBe('37.0 % ahead · builds go on about Wed 23:10 · no pause from Sun 19:59')
  const b = board({ ...SHIPPING, usage: u }, 60)
  expect([said(must(b, 'u-state')), runs(must(b, 'u-state'))[2], said(must(b, 'u-state-1'))])         // 56 inside: the hours wrap
    .toEqual(['  pause 55 % · builds go on about Wed 22:00, in about', ['Wed 22:00', 'success'], '  21 h'])
})

test("the week's last 12 h: no pause mark, and the card says there is no pause", () => {
  const u = { ...RUNNING.usage!, week: 98, calendar: 95, pace: '3 % ahead', gate_points: 0, gate_free: true, gate_opens: '' }
  expect(usageShape({ ...u, gate_points: 2 }, 100).map((c) => c.role).includes('gatemark')).toBe(false)
  const card = texts(must(board({ ...SHIPPING, usage: u }, 160), 'usage')).join('|')
  expect(card).toMatch(/\|no pause in the week's last 12 h$/)
  expect(card).not.toMatch(/pause \d+ %/)
})

test('a high week mid-week still pauses: no off stretch, the pause mark where the line is; red once builds wait', () => {
  const u = { ...RUNNING.usage!, week: 90, calendar: 50, pace: '40 % ahead', gate_points: 15 }    // once: no pause from 85 %
  const roles = usageShape(u, 100).map((c) => c.role)
  expect([roles[60], roles[65]]).toEqual(['resumemark', 'gatemark'])               // the resume line 5 under
  expect(roles.filter((r) => !['used', 'tip', 'track', 'resumemark', 'gatemark', 'calendar'].includes(r))).toEqual([])
  const tone = (pace: string, gate_points = 0) => weekTone({ ...u, pace, gate_points })
  expect([tone('on pace'), tone('1 % ahead'), tone('5.0 % ahead', 5), tone('6 % ahead', 5), tone('2 % to spare')])
    .toEqual(['success', 'error', 'warning', 'error', 'success'])
})

test('in the share and work-day choices the week is red only at or past where builds stop, amber when ahead of the calendar, else green', () => {
  const u = { ...RUNNING.usage!, week: 96.7, week_used: undefined, calendar: 50, pace: '46 % ahead', gate_points: 5, gate_held: false }
  for (const mode of ['share', 'workdays'] as const) {
    const tone = (week: number, pace: string, keep = 1) => weekTone({ ...u, gate_mode: mode, gate_keep: keep, week, pace })
    expect([tone(96.7, '46 % ahead'), tone(98.9, '46 % ahead'), tone(99, '46 % ahead'), tone(99.5, '1 % to spare'), tone(60, '10 % ahead', 20),
      tone(80, '10 % ahead', 20), tone(50, 'on pace', 20), tone(98.5, 'on pace', 1.5), tone(98.4, 'on pace', 1.5)])
      .toEqual(['warning', 'warning', 'error', 'error', 'warning', 'error', 'success', 'error', 'success'])
  }
})

test('the card fits at every width, its lines never wrap, the box always there', () => {
  for (const cols of [60, 80, 95, 110, 115, 120, 140, 160]) {
    for (const g of [{ gate_points: 50, calendar: 11 }, { gate_points: 15 }, { gate_points: 22, gate_on: false }, { gate_points: 5 },
      { gate_points: 0, gate_back: 'Thu 14:20' }, { gate_points: 0, gate_free: true, gate_opens: '' }]) {
      const d = { ...SHIPPING, usage: { ...SHIPPING.usage!, ...g, week: 43, pace: '3 % ahead' } }   // the card, not the calm line
      const b = board(d, cols)
      const card = must(b, 'usage')
      for (const line of inFlow(card)) fits(line, Number(card.props?.width) - 4)
      expect(find(must(b, 'w-usage'), 'gate-box')?.type).toBe(g.gate_on === false ? undefined : 'Client')   // the box is always there, but in the whole week
      expect(said(must(b, 'u-cal'))).toMatch(/^┃ calendar \d+\.\d %( · resets Mon 08:00)?$/)
    }
  }
})

test('the week shows tenths: the week, the calendar and the gap add up (18.9 - 16.6 = 2.3)', () => {
  const u = { ...RUNNING.usage!, week: 18, week_used: 18.9, calendar: 16.6, pace: '2.3 % ahead', gate_points: 0 }
  const card = lines(u, 47)
  expect(card).toContain('Week            18.9 % · 2.3 % ahead')
  expect(card.some((l) => l.startsWith('┃ calendar 16.6 %'))).toBe(true)
  expect(paceWords({ ...u, pace: 'on pace' })).toBe('on pace')
})

test('the week bar: used, the calendar tick and the pause mark, and the lines that name them', () => {
  const u = { ...RUNNING.usage!, week: 20, calendar: 40, gate_points: 15 }
  const roles = usageShape(u, 100).map((c) => c.role)
  expect(roles[55]).toBe('gatemark')
  expect(roles[40]).toBe('calendar')
  expect(roles.slice(0, 20).every((r) => r === 'used')).toBe(true)
  expect(roles.slice(56).every((r) => r === 'track')).toBe(true)                    // no off stretch
  expect(usageText(u, 20).map((x) => x.t).join('')).toBe('━━━━━━━━┃━┇┇━━━━━━━━')   // the resume tick, then the pause's
  const card = lines(u, 47)
  expect(card).toContain('┃ calendar 40.0 % · resets Mon 08:00')
  const row = card.indexOf('┇ Builds may use up to the calendar ▾')
  expect(card.slice(row, row + 6)).toEqual(['┇ Builds may use up to the calendar ▾', BOX + 'ahead at most: pause at 55 %', BOX + 'lower to go on: at 50 %',
    BOX + "the calendar's pace at first", BOX + 'corner: 0 sharp, 1 soft', '  pause 55 %'])
  expect(card.at(-1)).toBe('no pause from Sun 20:00')
})

// The maintainer's drawing, 2026-10-09: a card 35 columns inside (39 wide; 37, the narrowest, gives 33)
const DRAWN = { ...RUNNING.usage!, window: 44, window_resets: '01:49', week: 44, week_resets: 'Mon 12 07:59', calendar: 28,
  pace: '16 % ahead', gate_points: 25, gate_opens: 'Sun 19:59' }
// The card's rows as drawn on its own, `cols` wide (the board gives it the whole width): its words, a bar's characters, '' for the gap
const none = () => {}
const lines = (u: Usage_, cols: number) => cardRows(drawPart(() => Usage({ usage: u, width: cols, room: roomOf(SHIPPING), chart: 'week', onChart: none, onGateMode: none })), calm(u) ? 'usage-calm' : 'usage')
const WEEK_BAR = '─'.repeat(10) + '┃' + '─'.repeat(4) + '╴' + '─┇─┇' + '─'.repeat(15)   // thin, as the window's; resume, pause

test('the card: the 5-hour window, then the week in the same shape, the grey lines under it led by their marks', () => {
  expect(lines(DRAWN, 39)).toEqual([
    '▾ USAGE',
    '',
    '5-hour window 44 % · resets 01:49',
    '─'.repeat(35),
    '',
    'Week          44.0 % · 16.0 % ahead',
    WEEK_BAR,
    '',
    '┃ calendar 28.0 %',                                                            // its reset no longer fits
    '',
    ...GATE_ROW,                                                                      // a narrow card: the dropdown under the words
    BOX + 'ahead at most: pause at',                                                  // the boxes from column 2, their words after them
    BOX + '53 %',
    BOX + 'lower to go on: at 48 %',
    BOX + "the calendar's pace at",
    BOX + 'first',
    BOX + 'corner: 0 sharp, 1 soft',
    '  pause 53 %',
    '',
    'no pause from Sun 19:59',
  ])
  const b = board({ ...SHIPPING, usage: DRAWN }, 39)
  expect(runs(must(b, 'u-week'))).toEqual([['Week          ', 'inactive'], ['44.0 %', undefined], [' · ', 'inactive'], ['16.0 % ahead', 'warning']])
  expect(runs(must(b, 'u-win'))).toEqual([['5-hour window ', 'inactive'], ['44 %', undefined], [' · ', 'inactive'], ['resets 01:49', 'inactive']])
  expect(find(must(b, 'w-usage'), 'gate-box')?.props?.props).toEqual({ points: 25, on: true, max: 50, bare: true })   // lifted over its line
  expect(find(must(b, 'w-usage'), 'gap-box')?.props?.props).toEqual({ points: 5, on: true, max: 25, bare: true })
  expect(lines({ ...DRAWN, pace: '3 % to spare' }, 39)[5]).toBe('Week        44.0 % · 3.0 % to spare')
  expect(lines({ ...DRAWN, pace: 'on pace' }, 39)[5]).toBe('Week            44.0 % · on pace')
  expect(lines({ ...DRAWN, estimated: true }, 39).slice(2, 6)).toEqual(['5-hour window ≈ 44 % · resets 01:49', '─'.repeat(35),
    '',
    'Week        ≈ 44.0 % · 16.0 % ahead'])                                         // the names' column gives before the pace
})

test('the card in the whole week: "builds never wait" under the pick, no pause mark, no "no pause" line', () => {
  const off = { ...DRAWN, gate_on: false }
  expect(lines(off, 39).slice(6)).toEqual([WEEK_BAR.replace(/┇/g, '─'), '', '┃ calendar 28.0 %', '',
    '┇ Builds may use', '  the whole week ▾', '  builds never wait'])
  expect(lines(off, 47).slice(-2)).toEqual(['┇ Builds may use the whole week ▾', '  builds never wait'])
  expect(lines(off, 100).slice(-2)).toEqual(['┇ Builds may use the whole week ▾', '  builds never wait'])
  expect(find(must(board({ ...SHIPPING, usage: off }, 39), 'w-usage'), 'gate-box')).toBeUndefined()   // no box: no number
  expect(lines({ ...DRAWN, gate_free: true, gate_opens: '' }, 39).at(-1)).toBe("no pause in the week's last 12 h")
})

test('a narrow card drops each line\'s last parts, its gate\'s words under the controls; the box stays', () => {
  expect(lines(DRAWN, 37)).toEqual(['▾ USAGE', '', '5-hour window 44 % · resets 01:49', '─'.repeat(33), '', 'Week        44.0 % · 16.0 % ahead',
    expect.any(String), '', '┃ calendar 28.0 %', '', ...GATE_ROW, BOX + 'ahead at most: pause', BOX + 'at 53 %', BOX + 'lower to go on: at', BOX + '48 %', BOX + "the calendar's pace at", BOX + 'first', BOX + 'corner: 0 sharp, 1', BOX + 'soft',
    '  pause 53 %', '', 'no pause from Sun 19:59'])
  expect(lines({ ...DRAWN, estimated: true }, 37).slice(2, 6)).toEqual(['5-hour window ≈ 44 %', '─'.repeat(33),
    '',
    'Week      ≈ 44.0 % · 16.0 % ahead'])                                             // the names' column gives before the pace
  const b = board({ ...SHIPPING, usage: DRAWN }, 37)
  for (const line of inFlow(must(b, 'usage'))) fits(line, 33)
  expect(find(must(b, 'w-usage'), 'gate-box')?.type).toBe('Client')
  const parts = [[{ t: 'calendar 28 %' }], [{ t: 'resets Mon 07:59' }]]
  expect(fitParts(parts, 34).map((x) => ('t' in x ? x.t : '')).join('')).toBe('calendar 28 % · resets Mon 07:59')
  expect(fitParts(parts, 31)).toEqual([{ t: 'calendar 28 %' }])
  expect(fitParts(parts, 5)).toEqual([{ t: 'calendar 28 %' }])                    // the first stays: its line cuts it
})

test('the bar: the resume line\'s green tick under the pause tick, the gap under it; none with its switch off or no gap', () => {
  const u = { ...DRAWN, gate_points: 25, gate_gap: 5 }                               // the calendar 28: pause 53, resume 48
  const marks = (w: typeof u) => usageShape(w, 100).flatMap((c, i) => (/mark/.test(c.role) ? [[c.role, i]] : []))
  expect(marks(u)).toEqual([['resumemark', 48], ['gatemark', 53]])
  expect(usageText(u, 100)).toContainEqual({ t: '┇', c: 'success' })
  expect([marks({ ...u, gate_resume: false }), marks({ ...u, gate_gap: 0 })]).toEqual([[['gatemark', 53]], [['gatemark', 53]]])
})
