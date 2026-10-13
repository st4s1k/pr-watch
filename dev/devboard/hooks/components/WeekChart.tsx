// The Usage card's week under its Week line. Where the terminal draws pictures (terminal.ts: Ghostty) and the week's
// hours were read: a chart 6 rows by the card's width (weekchart.ts), the days' names under it in the board's font;
// or, picked from the line's "Week ▾", the day that holds now (DayChart.tsx). Elsewhere the one-row bar, never an
// empty picture box (specs/board-ghostty.md)
import { CHART_ROWS } from '../chart.ts'
import type { Room } from '../dayroom.ts'
import { dayOf, type Chart } from '../dayview.ts'
import type { Usage, WeekSeries } from '../model.ts'
import { pad } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Painted } from '../ui/Painted.tsx'
import { weekPicture } from '../weekchart.ts'
import { dayRows } from './DayChart.tsx'

// "Mon     Tue     Wed …": each day's name where its day starts; its first letter where a day has under 4 columns
export function dayRow(days: string[], width: number) {
  const at = (d: number) => Math.round((d / 7) * width)
  return days.map((name, d) => {
    const room = at(d + 1) - at(d)
    return room < 1 ? '' : pad(name.slice(0, room < 4 ? 1 : room - 1), room)
  }).join('')
}

// The terminal draws pictures and the week's hours were read
const charted = (u: Usage): u is Usage & { series: WeekSeries } => !!(drawing().terminal && drawing().pictures && u.series)

// The chart the card draws: none where it draws no picture (the one-row bar, and no dropdown); the day when picked and
// the hours say when the week started, else the week
export const shownChart = (u: Usage, pick: Chart): Chart | null =>
  (!charted(u) ? null : pick === 'day' && dayOf(u.series, u) ? 'day' : 'week')

// The rows under the Week line; the day's with the gate's room at now (dayroom.ts)
export function weekRows(u: Usage, width: number, pick: Chart = 'week', room: Room | null = null) {
  const { el, palette } = drawing()
  if (!charted(u)) return [<Painted key="week" columns={width} draw={{ kind: 'usage', usage: u, thin: true }} />]
  const day = pick === 'day' ? dayOf(u.series, u, room) : null
  if (day) return dayRows(u, day, width)
  return [
    <el.Image key="week-chart" source={weekPicture(u.series, u, palette, width, CHART_ROWS)} columns={width} rows={CHART_ROWS}
      alt={'The week: ' + u.week + ' % used'} />,
    <Line key="u-days" width={width} segs={[{ t: dayRow(u.series.days, width), c: 'inactive' }]} />,
  ]
}
