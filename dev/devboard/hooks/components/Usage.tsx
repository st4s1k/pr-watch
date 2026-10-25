// Usage: two lines of one shape, the 5-hour window and then the week, each its % in one column over a thin bar (the
// maintainer, 2026-10-09: "can you make something like this for the week under the 5 hour but with extra info
// things"). A blank line under the title, one between the window's bar and the week (the maintainer, 2026-10-12, on Ghostty's
// block bar: "need space between the 5h line and week"; none before, 2026-10-09) and one under the week's bar; one between
// the calendar and the gate, whose marks a terminal that draws ┃ and ┇ edge to edge (Ghostty) joins into one bar (the
// maintainer, 2026-10-09: "I think we need a space here"). Under the week's bar, grey lines led by the mark each names: ┃
// the calendar and when the week resets, ┇ "Builds may use …", the gate's one row, its box and what it does now
// (BuildsMay.tsx). Any other line that does not fit drops its last part. Narrow and calm (not ahead, not near the gate),
// two lines: the week's bar and words, then the gate, its dropdown and words. In Ghostty the week's bar is a chart with
// the days under it (WeekChart.tsx), and the week's name a dropdown: "Week ▾" picks the week or the day that holds now
// (DayChart.tsx; the maintainer, 2026-10-12). In budget and rate mode the builds' own line's lines follow the gate
// (Budget.tsx, mockups/usage-builds-budget "A"); in the calendar's, a line for each mark the week's chart draws
// (weekmarks.ts), a blank line before each; "no pause from …" last (the maintainer, 2026-10-14: "move it to the bottom",
// "and space between legend items").
import { withNext, type Room } from '../dayroom.ts'
import { CHARTS, chartOf, type Chart } from '../dayview.ts'
import type { Usage as Week } from '../model.ts'
import { aheadOf, allowedOf, behindOf, buildsOf, gateOf, gateParts, keepLine, modeNow, ownMode, stopWords, tenth, usedOf } from '../gate.ts'
import { fitParts, pad, segsWidth, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { weekTone } from '../usagebar.ts'
import { inside } from '../ui/Card.tsx'
import { Dropdown, face } from '../ui/Dropdown.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { Painted } from '../ui/Painted.tsx'
import { goesOn, marksOf, type Mark } from '../weekmarks.ts'
import { aboutHours, climbRate, turnOf } from '../zigzag.ts'
import { outParts, shareParts, type GoOn } from './Budget.tsx'
import { buildsMayRows, modeDrop } from './BuildsMay.tsx'
import type { CreditIn } from './Credit.tsx'
import { shownChart, weekRows } from './WeekChart.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// When builds go on after the wait that holds now: the zig-zag's time (in budget mode the next build's, budget.ts) and
// how many hours from now where the week's hours were read (weekmarks.ts), else usage.ts's time while builds wait; null
// when they do not wait
function goOnOf(u: Week): GoOn | null {
  const back = u.series ? goesOn(u.series, u) : null
  return back ? { time: back.time, hours: back.hours, share: back.share, free: back.free }
    : gateOf(u).waits && u.gate_back ? { time: u.gate_back, hours: null, share: null, free: false } : null
}

// ", in about 18 h", when it is known
const inHours = (g: { hours: number | null }) => (g.hours != null ? ', in ' + aboutHours(g.hours) : '')

// What the gate does: "on pace · no pause from Sun 20:00", or "2 % ahead · builds go on about Thu 14:20, in about 18 h
// · no pause from Sun 20:00" (the calendar and the builds' own line); "builds never wait" (the whole week), "builds stop
// at 84 %" (a share kept for your own work). The most parts that fit `room`, the first part first
export function gateWords(u: Week, room = 99) {
  const g = goOnOf(u)
  const stop = stopWords(u)
  if (stop) return stop
  const parts = gateParts(u, g ? 'builds go on about ' + g.time + inHours(g) : '')
  return [...parts.map((_, i) => parts.slice(0, parts.length - i).join(' · ')), ''].find((w) => textWidth(w) <= room) || ''
}

// The pace, on the calm line and the card alike: "2 % ahead", "on pace" or "20 % behind"
export const paceWords = (u: Week) => (aheadOf(u) > 0 ? tenth(aheadOf(u)) + ' % ahead' : behindOf(u) > 0 ? tenth(behindOf(u)) + ' % behind' : 'on pace')

// The card's: the pace; '' with no pace line
const weekPace = (u: Week) => (!u.pace ? '' : paceWords(u))

const percent = (u: Week, n: number) => (u.estimated ? '≈ ' : '') + n + ' %'
// The week's, with its tenths (Anthropic's whole % plus this Mac's use since it went up)
const weekPercent = (u: Week) => (u.estimated ? '≈ ' : '') + tenth(usedOf(u)) + ' %'

// The names' column, where both % start: 16 wide, down to the week's name ("Week ▾") before the week drops its pace; the window row keeps its own 14
const nameWidth = (u: Week, w: number) => Math.max(7, Math.min(16, w - textWidth(weekPercent(u) + (u.pace ? ' · ' + weekPace(u) : ''))))

// A line's head: its name in grey, then its % in bold, ≈ before an estimate
const head = (u: Week, name: string, n: number, col: number): Seg[] => [grey(pad(name, col)), { t: percent(u, n), b: true }]

// "5-hour window   44 % · resets 01:49"
const windowParts = (u: Week, col: number): Seg[][] =>
  [head(u, '5-hour window', u.window, col), u.window_resets && u.window_resets !== 'none open' ? [grey('resets ' + u.window_resets)] : []]

// "Week            44 % · 16 % ahead", the pace in the week's tone; `name` in place of the grey "Week"
const weekParts = (u: Week, col: number, name: Seg[]): Seg[][] =>
  [name.length ? [...name, { t: weekPercent(u), b: true }] : [grey(pad('Week', col)), { t: weekPercent(u), b: true }], u.pace ? [{ t: weekPace(u), c: weekTone(u) }] : []]

// Where the card draws a chart, the week's name is the dropdown that picks it: "Week ▾" (Week, Day), then spaces to
// the % column; elsewhere none
function chartName(shown: Chart | null, col: number, onChart?: (pick: Chart) => void): Seg[] {
  if (!shown) return []
  const shut = { options: CHARTS, value: shown }
  const w = textWidth(face(shut))
  return [{ element: <Dropdown key="u-chart" {...shut} onPick={(v) => onChart?.(chartOf(v))} />, columns: w }, grey(' '.repeat(Math.max(1, col - w)))]
}

// "┃ calendar 28 % · resets Mon 07:59": the week's reset by its weekday and time, no date ("Mon 12 07:59")
const calendarParts = (u: Week): Seg[][] => [u.calendar != null ? [{ t: '┃ ', b: true }, grey('calendar ' + tenth(u.calendar) + ' %')] : [],
  u.week_resets ? [grey('resets ' + u.week_resets.replace(/^(\w+) \d+ /, '$1 '))] : []]

// A mark the week's chart draws, named: "┇ runs out · at this week's usual pace, 1.5 % an hour: builds run about 6 h,
// then wait about 8 h" in red (zigzag.ts turnOf; with no gap or the resume line off "held to the pause line", with the
// gate off no turn), "┋ calendar catches up · if you use nothing more"
function markParts(m: Mark, u: Week): Seg[][] {
  if (m.kind === 'meet') return [[{ t: '┋ ', b: true }, grey('calendar catches up')], [grey('if you use nothing more')]]
  const rate = u.series ? climbRate(u.series) : null
  const pace = rate != null ? "at this week's usual pace, " + rate.toFixed(1) + ' % an hour' : ''
  const turn = u.series ? turnOf(u.series, u) : null
  const how = !gateOf(u).on ? '' : !turn ? ', held to the pause line'
    : turn.run == null ? ', under the pause line' : ': builds run ' + aboutHours(turn.run) + ', then wait ' + aboutHours(turn.wait)
  return [[{ t: '┇ ', c: 'error' }, grey('runs out')], ...(pace ? [[grey(pace + how)]] : [])]
}

// From when nothing pauses, "no pause from Sun 19:59"; in the week's last 12 h, that nothing pauses, in the words that
// fit; nothing where the gate's choice has no pause line to lift (the whole week, a share kept)
function freeParts(u: Week, w: number): Seg[][] {
  if (!gateOf(u).on) return []
  if (!u.gate_free) return u.gate_opens ? [[grey('no pause from ' + u.gate_opens)]] : []
  return [[grey(["no pause in the week's last 12 h", 'no pause in the last 12 h', 'no pause now'].find((t) => textWidth(t) <= w) || 'no pause')]]
}

// Calm: not ahead of the calendar, and not within two points of where builds pause; in the builds' own line modes, the
// builds not within two points of their line; where a share is kept, the week not within two points of where builds stop
export function calm(u: Week) {
  if (aheadOf(u) > 0) return false
  if (ownMode(u)) return !gateOf(u).waits && buildsOf(u) < (allowedOf(u) ?? Infinity) - 2
  if (modeNow(u) === 'calendar') return u.calendar == null || u.week < u.calendar + u.gate_points - 2
  return usedOf(u) < (keepLine(u) ?? Infinity) - 2
}

// room: the gate's room at now, for the Day view (dayroom.ts; in budget mode every view's go-on: withNext); onGateMode:
// the gate row's dropdown picked a mode; credit: the API credit's switch and record (Credit.tsx)
type UsageProps = { usage?: Week | null; width: number; chart?: Chart; onChart?: (pick: Chart) => void; room?: Room | null
  onGateMode?: (mode: string) => void; credit?: CreditIn }

// Its title line while folded: "44 % · 2 % ahead · pause at 56 %" (the pace in the week's tone)
export function usageStatus(u: Week | null | undefined): TextSeg[] {
  if (!u) return [{ t: 'no numbers yet', c: 'warning' }]
  const g = gateOf(u)
  return [{ t: weekPercent(u), b: true }, { t: ' · ', c: 'inactive' }, { t: paceWords(u), c: weekTone(u) },
    ...(g.pauses ? [{ t: ' · pause at ' + g.pause + ' %', d: true }] : [])]
}

export function Usage({ usage, width, chart = 'week', onChart, room = null, onGateMode, credit }: UsageProps) {
  const iw = inside(width)
  const u = usage ? withNext(usage, room) : usage
  if (!u) {
    return (
      <BoardCard key="usage" width={width} title="Usage" status={usageStatus(u)}>
        <Line key="u-none" width={iw} segs={[{ t: 'usage gave no numbers yet.', c: 'warning' }]} />
      </BoardCard>
    )
  }
  const col = nameWidth(u, iw)
  const shown = shownChart(u, chart)
  const free = freeParts(u, iw)
  const line = (key: string, parts: Seg[][]) => (parts.some((p) => p.length) ? [<Line key={key} width={iw} segs={fitParts(parts, iw)} />] : [])
  const gapped = (key: string, parts: Seg[][]) => (parts.some((p) => p.length) ? [<Gap key={'u-gap-' + key} />, ...line('u-' + key, parts)] : [])
  const top = [<Gap key="u-gap" />, <Line key="u-win" width={iw} segs={fitParts(windowParts(u, Math.max(14, col)), iw)} />,
    <Painted key="window" columns={iw} draw={{ kind: 'mini', fraction: u.window / 100 }} />, <Gap key="u-gap-win" />,
    <Line key="u-week" width={iw} segs={fitParts(weekParts(u, col, chartName(shown, col, onChart)), iw)} />, ...weekRows(u, iw, chart, room, credit),
    <Gap key="u-gap-week" />]
  const own = ownMode(u)
  const marks = !own && modeNow(u) === 'calendar' && shown === 'week' && u.series ? marksOf(u.series, u).filter((m) => m.kind !== 'back') : []   // the go-on: the gate row says it
  return (
    <BoardCard key="usage" width={width} title="Usage" status={usageStatus(u)}>
      {top}
      {line('u-cal', calendarParts(u))}
      {calendarParts(u).some((p) => p.length) ? [<Gap key="u-gap-cal" />] : []}
      {buildsMayRows(u, iw, { goOn: goOnOf(u), onMode: onGateMode })}
      {own ? [...gapped('share', shareParts(u)), ...(shown === 'week' ? gapped('out', outParts(u)) : [])] : []}
      {marks.flatMap((m) => gapped(m.kind, markParts(m, u)))}
      {gapped('free', free)}
    </BoardCard>
  )
}

// The calm week in one line: its bar, %, pace, the calendar and where builds pause (with points); the words first, the
// bar the rest
export function UsageLine({ usage: u, width }: { usage: Week; width: number }) {
  const g = gateOf(u)
  const words: TextSeg[] = [{ t: '  ' + tenth(usedOf(u)) + ' %', b: true }, { t: '  ' + paceWords(u), c: weekTone(u) },
    { t: (u.calendar != null ? ' · calendar ' + tenth(u.calendar) + ' %' : '') + (g.pauses && u.gate_points > 0 ? ' · pause at ' + g.pause + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, width - 8 - segsWidth(words)))
  return <BoardLine key="usage" width={width}
    segs={[{ t: pad('USAGE', 8), d: true, b: true }, { key: 'week', columns: bar, draw: { kind: 'usage', usage: u } }, ...words]} />
}

export function GateLine({ usage: u, width, onGateMode }: { usage: Week; width: number; onGateMode?: (mode: string) => void }) {
  const mode = modeDrop(u, onGateMode)
  return <BoardLine key="u-gate" width={width} segs={[{ t: pad('GATE', 8), d: true, b: true }, mode, grey(' '),
    { t: gateWords(u, width - 8 - mode.columns - 1), c: 'inactive' }]} />
}
