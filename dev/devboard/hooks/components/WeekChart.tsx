// The Usage card's week under its Week line. Where the terminal draws pictures (terminal.ts: Ghostty) and the week's
// hours were read: a chart 6 rows by the card's width (weekchart.ts), its marks' times above it (weekmarks.ts), the
// days' names under it in the board's font, each where its day starts at midnight;
// or, picked from the line's "Week ▾", the day that holds now (DayChart.tsx), or Bar. Elsewhere, and with Bar, the
// one-row bar, never an empty picture box (specs/board-ghostty.md), under it while builds wait when they go on, and the
// chart's news in words when the week's hours were read. No name here is `h`: JSX calls `h`, and a local one in its place made a line a bare string
// ("about NaN h", 2026-10-14), which the box placing (layout.ts) does not count
import { CHART_ROWS } from '../chart.ts'
import type { Room } from '../dayroom.ts'
import { dayOf, type Chart } from '../dayview.ts'
import { budgetOf, buildsOf, gateOf, pressing, resumeOf } from '../gate.ts'
import type { Usage, WeekSeries } from '../model.ts'
import { fitParts, pad, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { Painted } from '../ui/Painted.tsx'
import { weekPicture } from '../weekchart.ts'
import { daysOf, goesOn, marksOf, timeRows, type Mark } from '../weekmarks.ts'
import { aboutHours, turnOf, zigzag } from '../zigzag.ts'
import { dayRows } from './DayChart.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// "Mon     Tue     Wed …": each day's name where its day starts (`starts`, in % of the week; a seventh of it each when
// not given); its first letter where a day has under 4 columns
export function dayRow(days: string[], width: number, starts: number[] = days.map((_, d) => (d / 7) * 100)) {
  const at = (i: number) => Math.round(((starts[i] ?? 100) / 100) * width)
  return days.map((name, i) => {
    const room = at(i + 1) - at(i)
    return room < 1 ? '' : pad(name.slice(0, room < 4 ? 1 : room - 1), room)
  }).join('')
}

// The marks' times, a row each, the top one first: "Fri 12:50" in red over where the week runs out, "Fri 16:00" in white
// over where the calendar catches up, "Thu 07:50" in green over where builds go on after the wait that holds now, each
// centred on its line
const TIMES: Record<Mark['kind'], Omit<TextSeg, 't'>> = { out: { c: 'error' }, meet: { b: true }, back: { c: 'success' } }
function timeLines(u: Usage & { series: WeekSeries }, width: number) {
  return timeRows(marksOf(u.series, u), width, CHART_ROWS).map((row, i) => {
    const segs: Seg[] = []
    let col = 0
    for (const p of row) {
      segs.push({ t: ' '.repeat(p.start - col) }, { t: p.mark.time, ...TIMES[p.mark.kind] })
      col = p.end + 1
    }
    return <Line key={'u-times-' + i} width={width} segs={segs} />
  })
}

// The terminal draws pictures and the week's hours were read
const charted = (u: Usage): u is Usage & { series: WeekSeries } => !!(drawing().terminal && drawing().pictures && u.series)

// The chart the card draws: none where it draws no picture (the one-row bar, and no dropdown); the day when picked and
// the hours say when the week started, the bar when picked, else the week
export const shownChart = (u: Usage, pick: Chart): Chart | null =>
  (!charted(u) ? null : pick === 'day' && dayOf(u.series, u) ? 'day' : pick === 'bar' ? 'bar' : 'week')

// The chart's news in words under the one-row bar (the maintainer, 2026-10-14: "if it is possible to display some of
// the new info we added to the usage on the linear view would be nice"): "runs out Fri 20:30 · catches up Fri 13:30 ·
// builds run about 6 h, wait about 8 h", each time in its mark's colour, the most needed first, the rest giving by
// width; no catch-up after the run-out (marksOf); none without the week's hours. While builds wait, the row over it
// says when they go on (barWait)
function barWords(u: Usage, width: number) {
  if (budgetOf(u) != null) return budgetWords(u, width)
  if (!u.series) return []
  const marks = marksOf(u.series, u)
  const [out, meet] = [marks.find((m) => m.kind === 'out'), marks.find((m) => m.kind === 'meet')]
  const turn = turnOf(u.series, u)
  const parts: Seg[][] = [out ? [grey('runs out '), { t: out.time, ...TIMES.out }] : [],
    meet ? [grey('catches up '), { t: meet.time, ...TIMES.meet }] : [],
    turn?.run != null ? [grey('builds run ' + aboutHours(turn.run) + ', wait ' + aboutHours(turn.wait))] : []]
  return parts.some((p) => p.length) ? [<Line key="u-bar-words" width={width} segs={fitParts(parts, width)} />] : []
}

// In budget mode (budget.ts): "builds 36 % of their 40 % · runs out Fri 18:40", the run-out red; the builds' part
// without the week's hours too (usage.py's words)
function budgetWords(u: Usage, width: number) {
  const out = u.series ? marksOf(u.series, u).find((m) => m.kind === 'out') : null
  const parts: Seg[][] = [[grey('builds '), { t: Math.round(buildsOf(u)) + ' %', b: true }, grey(' of their ' + budgetOf(u) + ' %')],
    out ? [grey('runs out '), { t: out.time, ...TIMES.out }] : []]
  return [<Line key="u-bar-words" width={width} segs={fitParts(parts, width)} />]
}

// While builds wait now, a row of its own over the words (the maintainer, 2026-10-14, on the Bar view: "a bit unclear
// how this bar is supposed to achieve resume ... is it when calendar reaches green?", then "yes build C"): "builds wait ·
// go on about 20:30, in about 8 h, when the green tick passes 66 %", "builds wait" red, the time green and bold, its
// day only when not today's (the zig-zag's go-on; usage.py's time without the week's hours); the tick the bar draws
// where builds go on (usagebar.ts): with the resume line off or no gap the amber one, at 0 points the calendar's white.
// The tick's part gives first, then the hours. None when builds do not wait (a wait holds or the zig-zag starts flat),
// with the gate off or in the week's last 12 h
function barWait(u: Usage, width: number) {
  if (budgetOf(u) != null) return budgetWait(u, width)
  if (!gateOf(u).on || u.gate_free || !(u.gate_held || (u.series && zigzag(u.series, u)?.waits))) return []
  const back = u.series ? goesOn(u.series, u) : null
  const time = back?.when ?? u.gate_back ?? ''
  const colour = resumeOf(u) <= 0 ? 'white' : resumeOf(u) < u.gate_points ? 'green' : 'amber'
  const tick = 'when the ' + colour + ' tick passes ' + u.week + ' %'
  const wait: TextSeg = { t: 'builds wait', c: 'error' }
  const segs = !time ? fitParts([[wait], [grey('go on ' + tick)]], width)
    : fitParts([[wait, grey(' · go on about '), { t: time, c: 'success', b: true }], back ? [grey('in ' + aboutHours(back.hours))] : [],
      [grey(tick)]], width, ', ')
  return [<Line key="u-bar-wait" width={width} segs={segs} />]
}

// In budget mode, while the builds wait: "builds wait · go on about Sun 17:40, in about 79 h", when their own line
// reaches them (budget.ts; usage.py's time without the week's hours); the hours give first
function budgetWait(u: Usage, width: number) {
  if (!gateOf(u).waits) return []
  const back = u.series ? goesOn(u.series, u) : null
  const time = back?.when ?? u.gate_back ?? ''
  const wait: TextSeg = { t: 'builds wait', c: 'error' }
  const segs = fitParts([[wait, ...(time ? [grey(' · go on about '), { t: time, c: 'success' as const, b: true }] : [])],
    back ? [grey('in ' + aboutHours(back.hours))] : []], width, ', ')
  return [<Line key="u-bar-wait" width={width} segs={segs} />]
}

// The rows under the Week line; the day's with the gate's room at now (dayroom.ts)
export function weekRows(u: Usage, width: number, pick: Chart = 'week', room: Room | null = null) {
  const { el, palette } = drawing()
  if (!charted(u) || pick === 'bar') {
    const said = [...barWait(u, width), ...barWords(u, width)]           // a blank row between the bar and its words (the
    return [<Painted key="week" columns={width} draw={{ kind: 'usage', usage: u, thin: true }} />,   // maintainer: "too crammed here,
      ...(said.length ? [<Gap key="u-gap-bar" />, ...said] : [])]                                   // need some space between the line and text")
  }
  const day = pick === 'day' ? dayOf(u.series, u, room) : null
  if (day) return dayRows(u, day, width)
  const days = daysOf(u.series)
  return [
    ...timeLines(u, width),
    <el.Image key="week-chart" source={weekPicture(u.series, u, palette, width, CHART_ROWS, pressing())} columns={width} rows={CHART_ROWS}
      alt={'The week: ' + u.week + ' % used'} />,
    <Line key="u-days" width={width} segs={[{ t: days ? dayRow(days.names, width, days.at) : dayRow(u.series.days, width), c: 'inactive' }]} />,
  ]
}
