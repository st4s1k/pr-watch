// The Usage card's Day view as a picture (its numbers: dayview.ts): a faint line at every hour and a stronger one every
// 3 h, what was used so far with the area under it and a dot at now in the week's tone, the calendar as a grey line,
// where builds pause as an amber dashed line, and the last 3 h's pace dotted from now: up to where it meets that line
// (a ring there, a dotted drop under it), else to the day's end. No words in it: the hours are a text row under it.
// Pure, no $.
import type { ImageSource } from 'claude-code'
import { clip, keeper, scale, sizeOf, type At } from './chart.ts'
import { HOUR, type Day } from './dayview.ts'
import { base64 } from './base64.ts'
import { mix, type Palette, type Rgb } from './palette.ts'
import { area, canvas, dot, line, polyline, ring, upright } from './pixels.ts'

// The chart's pixels, `columns` by `rows` cells, the used and the pace in `tone`
export function dayPixels(day: Day, tone: Rgb, p: Palette, columns: number, rows: number) {
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const at = scale(width, height, [day.from, day.to], [day.low, day.high])
  const [top, foot] = [at([day.from, day.high])[1], at([day.from, day.low])[1]]
  const draw = (l: [At, At], c: Rgb, dash: number) => {           // a line cut to the chart's height
    const part = clip(l, [day.low, day.high])
    if (part) line(cv, at(part[0]), at(part[1]), c, 2, dash)
  }
  for (let h = 1; h < 24; h++) upright(cv, at([day.from + h * HOUR, 0])[0], top, foot, p.track, h % 3 ? 0.45 : 1)   // the hours
  const used = day.used.map(at)
  area(cv, used, foot, tone, 0.25)
  draw(day.calendar, mix(p.track, p.tick, 0.45), 0)
  if (day.line) draw(day.line, p.warning, 8)
  const now = used[used.length - 1]!
  if (!day.over) draw([day.used[day.used.length - 1]!, day.end], tone, 3)                 // the pace
  if (day.cross) {
    const met = at(day.cross)
    upright(cv, met[0], met[1] + 6, foot, tone, 0.6, 3)
    ring(cv, met, 6, 2, tone)
  }
  polyline(cv, used, tone, 3)
  dot(cv, now, 5, tone)
  return { rgba: base64(cv.px), width, height }
}

const kept = keeper()

// The chart as an Image's source, drawn again only when a number in it changed (chart.ts)
export const dayPicture = (day: Day, tone: Rgb, p: Palette, columns: number, rows: number): ImageSource =>
  kept([day, tone, p, columns, rows], () => dayPixels(day, tone, p, columns, rows))
