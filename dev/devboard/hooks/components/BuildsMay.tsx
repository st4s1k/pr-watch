// "Builds may use …" on the Usage card (the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put them
// together somehow beautifully", to two stacked dropdowns: "I don't understand how to use it", then "yes" to the one
// sentence, mockups/usage-onemode C): the gate's switch, mode dropdown, resume row and keep row in one row, "┇ Builds may
// use [the whole week ▾]". The choice's box (its number, gatebox.tsx bare: no switch) sits under it, in line with the
// dropdown's column (a narrow card: from column 2), then one line of what it does now. Eight choices, each its menu row's
// name and its effect from the live week: auto (the first: the builds' curve, free from Fri 17:00, five boxes; the
// maintainer, 2026-10-20), auto (daily: your learned work day kept, the rest evenly to the reset; 2026-10-15: "yes";
// no box), the whole week, all but my work days (a share kept for each work day left),
// all but a fixed share, up to the calendar (the pause line, its second box where builds go on, and the curve's two),
// their own budget,
// their own rate (the maintainer, 2026-10-19: "yes, speed limit, fold it in"). The mark's colour is the choice's: red
// where builds stop for your share (the charts' keep line), warning for the calendar, blue for the builds' own line,
// grey for the whole week. Only builds wait; your sessions and PR Watch's never.
import { allowedOf, dayEndOf, FIELD, gapOf, gateNow, gateOf, keepLine, modeNow, tenth, usedOf } from '../gate.ts'
import { BARE, DAYS, type Unit } from '../gatebox.tsx'
import type { GateMode, Usage } from '../model.ts'
import { dayHm } from '../reader/clock.ts'
import { resumePoint } from '../gatepause.ts'
import { keptOf, MODES, workdayNames, workdaysLeft } from '../reader/gatemode.ts'
import { aboutHours } from '../zigzag.ts'
import { type ElementSeg, type TextSeg, width as textWidth, wrapSegs } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown, face } from '../ui/Dropdown.tsx'
import { Line } from '../ui/Line.tsx'
import { goOnSegs, stateSegs, type GoOn } from './Budget.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })
const bold = (t: string): TextSeg => ({ t, b: true })
const ASK = 'Builds may use '                          // the row's words, the dropdown after them
const MARK = 2                                          // "┇ "
const BESIDE = 60                                       // a card this wide inside or wider: the box under the dropdown's column

// Where the choice's box starts: two columns before the dropdown's (a one-digit number then sits right under it), in
// a narrow card at column 2
const startOf = (w: number) => (w >= BESIDE ? MARK + textWidth(ASK) - 2 : 2)

const LABELS: Record<GateMode, string> = { auto: 'auto', 'auto-daily': 'auto (daily)', whole: 'the whole week', workdays: 'all but my work days', share: 'all but a fixed share',
  calendar: 'up to the calendar', budget: 'their own budget', rate: 'their own rate' }

// "Fri 17:00": where the builds are free from (gate.json's free day and hour)
const freeWords = (u: Usage) => `${DAYS[gateNow(u).freeDay]} ${String(gateNow(u).freeHour).padStart(2, '0')}:00`

// The longest face the dropdown has ("all but a fixed share ▾"): a card too narrow for it beside "Builds may use" puts the
// dropdown on a line of its own under it, the same for every pick
const FACE_W = Math.max(...Object.values(LABELS).map((l) => textWidth(l) + 2))

// What the Usage card hands over: the dropdown's pick, and when builds go on as the card reads it (Usage.tsx goOnOf)
export type BuildsMayProps = { goOn: GoOn | null; onMode?: (mode: string) => void }

type Week = Usage & { gate_mode: GateMode }

// The week's pace line as the work days count it: [the read's time, the reset]; null with no pace line read
const spanOf = (u: Usage): [Date, Date] | null => (u.pace_line ? [new Date(u.pace_line.now), new Date(u.pace_line.to)] : null)

// The choice's effect now, a menu row's note (word for word the maintainer's, mockups/usage-onemode): "8 % a work day:
// stop at 84 % now"; each from the live week, whatever the pick is
function noteOf(mode: GateMode, u: Usage): string {
  const { keepDay, keep, budget, rate, start, under } = gateNow(u)
  const span = spanOf(u)
  const stop = (kept: number | null) => (kept != null && (mode !== 'workdays' || span) ? ': stop at ' + (100 - kept) + ' % now' : '')
  const notes: Record<GateMode, string> = {
    whole: 'they never wait',
    workdays: keepDay + ' % a work day' + stop(keptOf('workdays', keep, keepDay, span?.[0] ?? null, span?.[1] ?? null, dayEndOf(u))),
    share: keep + ' % kept' + stop(keep),
    calendar: u.gate_points + ' % ahead at most' + (gateOf(u).pause != null ? ': pause at ' + gateOf(u).pause! + ' %' : ''),
    budget: budget + ' % of the week, spread evenly',
    rate: rate + ' % a day, no catching up',
    auto: start + ' % a day at first, then ' + under + ' % under the calendar; no limit from ' + freeWords(u),
    'auto-daily': u.gate_auto_day != null ? 'keeps your ' + u.gate_auto_day.toFixed(1) + ' % a work day, the rest evenly' : 'learns your work day, the rest evenly',
  }
  return notes[mode]
}

// The choice in a word: "auto", "up to the calendar"
export const modeWord = (u: Usage) => LABELS[modeNow(u)]

// The dropdown, its open list one row a choice: its name and its effect now 
export function modeDrop(u: Usage, onMode?: (mode: string) => void): ElementSeg {
  const shut = { options: MODES.map((m) => ({ value: m, label: LABELS[m], note: noteOf(m, u) })), value: modeNow(u) }
  return { element: <Dropdown key="u-gate-mode" {...shut} onPick={(v) => onMode?.(v)} />, columns: textWidth(face(shut)) }
}

// The mark's colour: the choice's (see the top)
const MARKS: Record<GateMode, TextSeg['c']> = { auto: 'permission', 'auto-daily': 'permission', whole: 'inactive', workdays: 'error', share: 'error', calendar: 'warning',
  budget: 'permission', rate: 'permission' }

// A choice's box: a bare gatebox.tsx Client, the number to `max` (in whole numbers unless `step` says), its unit after it
// (% unless it says)
function boxOf(key: string, points: number, max: number, unit: Unit = '%', step = 1): ElementSeg {
  const { Client } = drawing().el
  const props = { points, on: true, max, bare: true, ...(unit === '%' ? {} : { unit }), ...(step === 1 ? {} : { step }) }
  return { element: <Client key={key} module="../gatebox.tsx" props={props} width={BARE} />, columns: BARE }
}

// The curve's boxes each with its words: the pause line's start and corner (the calendar's), the builds' start, their line
// under the calendar, the corner, and where they are free from (auto's). The unit is the box's own (the maintainer,
// 2026-10-20: "why is everything is percentages"): × for the pace, none for the corner, the day's name, the hour
const cornerBox = (u: Usage): [ElementSeg, TextSeg[]] => [boxOf('corner-box', gateNow(u).corner, 1, '', 0.1), [grey('corner: 0 sharp, 1 soft')]]
const pauseBoxes = (u: Usage): [ElementSeg, TextSeg[]][] => [
  [boxOf('pstart-box', gateNow(u).pauseStart, 10, '×'), [grey("the calendar's pace at first")]], cornerBox(u)]
const autoBoxes = (u: Usage): [ElementSeg, TextSeg[]][] => [
  [boxOf('start-box', gateNow(u).start, 100), [grey('a day at first')]],
  [boxOf('under-box', gateNow(u).under, 100), [grey('under the calendar')]],
  cornerBox(u),
  [boxOf('freeday-box', gateNow(u).freeDay, 7, 'day'), [grey('builds free from this day')]],
  [boxOf('freehour-box', gateNow(u).freeHour, 23, 'hour'), [grey('on, no limit')]]]

// The choice's boxes, each with its words after it: [the box, its words]; none for the whole week and auto (daily). The
// calendar has a second, where builds go on after a wait ("lower to go on: at 84 %", the 84 green), and the curve's two
function boxesOf(u: Week): [ElementSeg, TextSeg[]][] {
  const pause = gateOf(u).pause
  const { keepDay, keep, budget, rate } = gateNow(u)
  switch (u.gate_mode) {
    case 'workdays': return [[boxOf('gate-box', keepDay, FIELD.workdays!.max), [grey('for each work day left')]]]
    case 'share': return [[boxOf('gate-box', keep, FIELD.share!.max, '%', FIELD.share!.step), [grey('kept for your own work')]]]
    case 'calendar': return [[boxOf('gate-box', u.gate_points, FIELD.calendar!.max), [grey('ahead at most' + (pause != null ? ': pause at ' + pause + ' %' : ''))]],
      [boxOf('gap-box', gapOf(u), u.gate_points), [grey('lower to go on' + (u.calendar != null ? ': at ' : '')),
        ...(u.calendar != null ? [{ t: Math.round(resumePoint(u, u.calendar) * 10) / 10 + ' %', c: 'success' as const }] : [])]],
      ...pauseBoxes(u)]
    case 'auto': return autoBoxes(u)
    case 'budget': return [[boxOf('gate-box', budget, FIELD.budget!.max), [grey('of the week, spread evenly')]]]
    case 'rate': return [[boxOf('gate-box', rate, FIELD.rate!.max), [grey('a day, no catching up')]]]
    default: return []
  }
}

// A box line: `start` spaces, the box, its words wrapped in what is left, the next lines under the first
function boxLines(key: string, w: number, box: ElementSeg, words: TextSeg[]) {
  const start = startOf(w)
  const [first, ...rest] = wrapSegs(words, Math.max(8, w - start - BARE))
  return [<Line key={key} width={w} segs={[grey(' '.repeat(start)), box, ...(first ?? [])]} />,
    ...rest.map((segs, i) => <Line key={key + '-' + (i + 1)} width={w} segs={[grey(' '.repeat(start + BARE)), ...segs]} />)]
}

// "Thu, Fri left: 16 % stays yours", the share bold; null with no work day left
function keptSegs(u: Week): TextSeg[] | null {
  const span = spanOf(u)
  const end = dayEndOf(u)
  return span && workdaysLeft(...span, end) ? [grey(workdayNames(...span, end) + ' left: '), bold(Math.round(u.gate_keep ?? 0) + ' %'), grey(' stays yours')] : null
}

// "Thu, Fri left: 16 % stays yours · builds stop at 84 %", or "no work day left · builds may use it all"; " · they wait
// now" in red once the week is past the line
function workdaysSegs(u: Week): TextSeg[] {
  const kept = keptSegs(u)
  const lead: TextSeg[] = kept ? [...kept, grey(' · builds stop at ' + keepLine(u) + ' %')] : [grey('no work day left · builds may use it all')]
  return [...lead, ...waiting(u)]
}

// Auto (daily)'s: "you use about 7.6 % a work day · Thu, Fri left: 15 % stays yours · builds get 5 % until Mon 08:00, evenly";
// with nothing left for them (or a rate of 0), "builds wait until Mon 08:00" in red
function dailySegs(u: Week): TextSeg[] {
  const reset = u.pace_line ? dayHm(new Date(u.pace_line.to)) : ''
  const room = Math.max(0, 100 - usedOf(u) - (u.gate_keep ?? 0))
  const day: TextSeg[][] = u.gate_auto_day != null ? [[grey('you use about ' + u.gate_auto_day.toFixed(1) + ' % a work day')]] : []
  const left = keptSegs(u) ?? [grey('no work day left')]
  const none = room <= 0 || u.gate_auto_rate === 0
  const get: TextSeg[] = none ? [{ t: 'builds wait' + (reset ? ' until ' + reset : ''), c: 'error' }]
    : [grey('builds get '), bold(Math.round(room) + ' %'), grey((reset ? ' until ' + reset : '') + ', evenly')]
  return [...day, left, get].flatMap((p, i) => (i ? [grey(' · '), ...p] : p))
}

// Auto's: "builds' line 41.2 % now · no limit from Fri 17:00", in the free hours "no limit until Mon 08:00"; " · they wait
// now" in red when they are over their line
function autoSegs(u: Week): TextSeg[] {
  const line = allowedOf(u)
  const reset = u.pace_line ? ' until ' + dayHm(new Date(u.pace_line.to)) : ''
  const parts: TextSeg[][] = [
    ...(line != null && line < 100 ? [[grey("builds' line "), bold(tenth(line) + ' %'), grey(' now')]] : []),
    [grey(line === 100 ? 'no limit' + reset : 'no limit from ' + freeWords(u))],
    ...(gateOf(u).waits ? [[{ t: 'they wait now', c: 'error' as const }]] : [])]
  return parts.flatMap((p, i) => (i ? [grey(' · '), ...p] : p))
}

// " · they wait now" once the week is past the line the share kept sets
const waiting = (u: Usage): TextSeg[] => (keepLine(u) != null && usedOf(u) > keepLine(u)! ? [grey(' · '), { t: 'they wait now', c: 'error' }] : [])

// The calendar's: "pause 89 % · builds go on about Thu 07:50, in about 18 h", the time green; "on pace" with neither
function calendarSegs(u: Week, goOn: GoOn | null): TextSeg[] {
  const g = gateOf(u)
  const back: TextSeg[] = goOn ? [grey('builds go on about '), { t: goOn.time, c: 'success' }, ...(goOn.hours != null ? [grey(', in ' + aboutHours(goOn.hours))] : [])] : []
  const parts = [...(g.pauses ? [[grey('pause ' + g.pause + ' %')]] : []), ...(back.length ? [back] : [])]
  return parts.length ? parts.flatMap((p, i) => (i ? [grey(' · '), ...p] : p)) : [grey('on pace')]
}

// What it does now, one line (two while waiting in the builds' own line modes: when they go on)
function nowLines(u: Week, goOn: GoOn | null): TextSeg[][] {
  switch (u.gate_mode) {
    case 'whole': return [[grey('builds never wait')]]
    case 'workdays': return [workdaysSegs(u)]
    case 'share': return [[grey('builds stop at ' + keepLine(u) + ' % of the week'), ...waiting(u)]]
    case 'calendar': return [calendarSegs(u, goOn)]
    case 'auto': return [autoSegs(u), ...(goOn ? [goOnSegs(goOn)] : [])]
    case 'auto-daily': return [dailySegs(u), ...(goOn ? [goOnSegs(goOn)] : [])]
    default: return [stateSegs(u), ...(goOn ? [goOnSegs(goOn)] : [])]
  }
}

// The rows: the dropdown row, the choice's boxes, the now-line(s) two spaces in. Keys: u-gate (u-gate-pick when the
// dropdown is under it), u-gate-v, u-gate-gap, u-gate-3 to u-gate-5, u-state, u-back
const BOX_KEYS = ['u-gate-v', 'u-gate-gap', 'u-gate-3', 'u-gate-4', 'u-gate-5']
export function buildsMayRows(usage: Usage, w: number, { goOn, onMode }: BuildsMayProps) {
  const u: Week = { ...usage, gate_mode: modeNow(usage) }
  const mark: TextSeg = { t: '┇ ', c: MARKS[u.gate_mode] }
  const stacked = MARK + textWidth(ASK) + FACE_W > w
  const head = stacked ? [<Line key="u-gate" width={w} segs={[mark, grey(ASK.trimEnd())]} />,
    <Line key="u-gate-pick" width={w} segs={[grey('  '), modeDrop(u, onMode)]} />]
    : [<Line key="u-gate" width={w} segs={[mark, grey(ASK), modeDrop(u, onMode)]} />]
  const boxes = boxesOf(u).flatMap(([box, words], i) => boxLines(BOX_KEYS[i]!, w, box, words))
  const state = nowLines(u, goOn).flatMap((segs, i) => wrapSegs(segs, w - 2).map((s, j) =>
    <Line key={['u-state', 'u-back'][i] + (j ? '-' + j : '')} width={w} segs={[grey('  '), ...s]} />))
  return [...head, ...boxes, ...state]
}
