// The Usage card's week under its Week line. Where the terminal draws pictures (terminal.ts: Ghostty) and the week's
// hours were read: a chart 6 rows by the card's width (weekchart.ts), the days' names under it in the board's font.
// Elsewhere the one-row bar, never an empty picture box (specs/board-ghostty.md)
import type { Usage } from '../model.ts'
import { pad } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Painted } from '../ui/Painted.tsx'
import { weekPicture } from '../weekchart.ts'

export const CHART_ROWS = 6

// "Mon     Tue     Wed …": each day's name where its day starts; its first letter where a day has under 4 columns
export function dayRow(days: string[], width: number) {
  const at = (d: number) => Math.round((d / 7) * width)
  return days.map((name, d) => {
    const room = at(d + 1) - at(d)
    return room < 1 ? '' : pad(name.slice(0, room < 4 ? 1 : room - 1), room)
  }).join('')
}

export function weekRows(u: Usage, width: number) {
  const { el, terminal, pictures, palette } = drawing()
  if (!terminal || !pictures || !u.series) return [<Painted key="week" columns={width} draw={{ kind: 'usage', usage: u, thin: true }} />]
  return [
    <el.Image key="week-chart" source={weekPicture(u.series, u, palette, width, CHART_ROWS)} columns={width} rows={CHART_ROWS}
      alt={'The week: ' + u.week + ' % used'} />,
    <Line key="u-days" width={width} segs={[{ t: dayRow(u.series.days, width), c: 'inactive' }]} />,
  ]
}
