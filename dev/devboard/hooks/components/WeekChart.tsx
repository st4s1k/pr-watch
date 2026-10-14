// The Usage card's week under its Week line. Where the terminal draws pictures (terminal.ts: Ghostty) and the week's
// hours were read: a chart 6 rows by the card's width (weekchart.ts), its marks' times above it (weekmarks.ts), the
// days' names under it in the board's font, each where its day starts at midnight;
// or, picked from the line's "Week ▾", the day that holds now (DayChart.tsx), or Bar. Elsewhere, and with Bar, the
// one-row bar, never an empty picture box (specs/board-ghostty.md), and under it the chart's news in words when the
// week's hours were read. No name here is `h`: JSX calls `h`, and a local one in its place made a line a bare string
// ("about NaN h", 2026-10-14), which the box placing (layout.ts) does not count
import { CHART_ROWS } from '../chart.ts'
import type { Room } from '../dayroom.ts'
import { dayOf, type Chart } from '../dayview.ts'
import type { Usage, WeekSeries } from '../model.ts'
import { fitParts, pad, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Painted } from '../ui/Painted.tsx'
import { weekPicture } from '../weekchart.ts'
import { daysOf, marksOf, timeRows, type Mark } from '../weekmarks.ts'
import { aboutHours, turnOf } from '../zigzag.ts'
import { dayRows } from './DayChart.tsx'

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
// the new info we added to the usage on the linear view would be nice"): "runs out Fri 13:30 · catches up Fri 20:30 ·
// builds run about 6 h, wait about 8 h", each time in its mark's colour, the most needed first, the rest giving by
// width; none without the week's hours. While builds wait, the line under the gate says when they go on (Usage.tsx)
function barWords(u: Usage, width: number) {
  if (!u.series) return []
  const grey = (t: string): TextSeg => ({ t, c: 'inactive' })
  const marks = marksOf(u.series, u)
  const [out, meet] = [marks.find((m) => m.kind === 'out'), marks.find((m) => m.kind === 'meet')]
  const turn = turnOf(u.series, u)
  const parts: Seg[][] = [out ? [grey('runs out '), { t: out.time, ...TIMES.out }] : [],
    meet ? [grey('catches up '), { t: meet.time, ...TIMES.meet }] : [],
    turn?.run != null ? [grey('builds run ' + aboutHours(turn.run) + ', wait ' + aboutHours(turn.wait))] : []]
  return parts.some((p) => p.length) ? [<Line key="u-bar-words" width={width} segs={fitParts(parts, width)} />] : []
}

// The rows under the Week line; the day's with the gate's room at now (dayroom.ts)
export function weekRows(u: Usage, width: number, pick: Chart = 'week', room: Room | null = null) {
  const { el, palette } = drawing()
  if (!charted(u) || pick === 'bar') return [<Painted key="week" columns={width} draw={{ kind: 'usage', usage: u, thin: true }} />, ...barWords(u, width)]
  const day = pick === 'day' ? dayOf(u.series, u, room) : null
  if (day) return dayRows(u, day, width)
  const days = daysOf(u.series)
  return [
    ...timeLines(u, width),
    <el.Image key="week-chart" source={weekPicture(u.series, u, palette, width, CHART_ROWS)} columns={width} rows={CHART_ROWS}
      alt={'The week: ' + u.week + ' % used'} />,
    <Line key="u-days" width={width} segs={[{ t: days ? dayRow(days.names, width, days.at) : dayRow(u.series.days, width), c: 'inactive' }]} />,
  ]
}
