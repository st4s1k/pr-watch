// The week as a chart, where the terminal draws pictures (terminal.ts; specs/board-ghostty.md): Monday to Monday,
// what is used so far as a line and the area under it in the week's tone, the calendar as a grey diagonal, where
// builds pause (the calendar plus the gate's points) as an amber dashed line up to the week's last 12 h, a dot at now.
// No words in it: the days' names are a text row under it. Pure, no $.
import type { ImageSource } from 'claude-code'
import { gateOf } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { mix, type Palette } from './palette.ts'
import { base64 } from './base64.ts'
import { area, canvas, dot, line, polyline, type Point } from './pixels.ts'
import { weekTone } from './usagebar.ts'

export const CELL = { x: 16, y: 32 }                   // a cell's pixels: twice a cell of 8 by 16, for a sharp line
const MOST = 2048                                      // the widest picture an Image takes
const EDGE = 6                                         // room at the edges for the dot

type At = [number, number]                             // x and y in % (of the week's time, of the week used)

// Where builds pause, from where the pace line starts up to the week's last 12 h (nothing pauses there) or to 100 %;
// null with the gate off
export function pauseLine(s: WeekSeries, u: Usage): [At, At] | null {
  const points = u.gate_points
  if (!gateOf(u).on || points >= 100) return null
  const end = Math.min(s.opens, s.from + ((100 - points) / 100) * (100 - s.from))
  return end > s.from ? [[s.from, points], [end, points + ((end - s.from) / (100 - s.from)) * 100]] : null
}

// The chart's pixels, `columns` by `rows` cells
export function weekPixels(s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number) {
  const width = Math.min(MOST, columns * CELL.x)
  const height = rows * CELL.y
  const cv = canvas(width, height)
  const within = (n: number) => Math.max(0, Math.min(100, n)) / 100
  const at = ([x, y]: At): Point => [EDGE + within(x) * (width - 1 - 2 * EDGE), height - 1 - EDGE - within(y) * (height - 1 - 2 * EDGE)]
  const tone = p[weekTone(u)]
  for (let d = 1; d < 7; d++) line(cv, at([(d / 7) * 100, 0]), at([(d / 7) * 100, 100]), p.track)   // where each day starts
  const used = s.points.map(at)
  area(cv, used, at([0, 0])[1], tone, 0.25)
  line(cv, at([s.from, 0]), at([100, 100]), mix(p.track, p.tick, 0.45), 2)                         // the calendar
  const pause = pauseLine(s, u)
  if (pause) line(cv, at(pause[0]), at(pause[1]), p.warning, 2, 8)
  polyline(cv, used, tone, 3)
  const now = used[used.length - 1]
  if (now) dot(cv, now, 5, tone)
  return { rgba: base64(cv.px), width, height }
}

let last: { key: string; source: ImageSource } | null = null

// The chart as an Image's source, drawn again only when a number in it changed: a redraw of the pane gives the same
// source, which sends the terminal nothing
export function weekPicture(s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number): ImageSource {
  const key = JSON.stringify([s, weekTone(u), pauseLine(s, u), p, columns, rows])
  if (last?.key !== key) last = { key, source: weekPixels(s, u, p, columns, rows) }
  return last.source
}
