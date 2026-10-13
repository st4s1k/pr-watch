// The week as a chart, where the terminal draws pictures (terminal.ts; specs/board-ghostty.md): Monday to Monday,
// what is used so far as a line and the area under it in the week's tone, the calendar as a grey diagonal, where
// builds pause (the calendar plus the gate's points) as an amber dashed line up to the week's last 12 h, a dot at now.
// No words in it: the days' names are a text row under it. Pure, no $.
import type { ImageSource } from 'claude-code'
import { keeper, scale, sizeOf, type At } from './chart.ts'
import { gateOf } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { mix, type Palette } from './palette.ts'
import { base64 } from './base64.ts'
import { area, canvas, dot, line, polyline } from './pixels.ts'
import { weekTone } from './usagebar.ts'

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
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const at = scale(width, height, [0, 100], [0, 100])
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

const kept = keeper()

// The chart as an Image's source, drawn again only when a number in it changed (chart.ts)
export const weekPicture = (s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number): ImageSource =>
  kept([s, weekTone(u), pauseLine(s, u), p, columns, rows], () => weekPixels(s, u, p, columns, rows))
