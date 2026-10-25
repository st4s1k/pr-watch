// The API credit's bars under the week chart: one thin row of blue bars, one per hour with spending, its height that
// hour's dollars against the tallest, on the week chart's own x axis so each bar sits under its hour (the maintainer,
// 2026-10-24, mockup B). Pure, no $.
import type { ImageSource } from 'claude-code'
import { base64 } from './base64.ts'
import { WEEK_MS } from './curve.ts'
import { HOUR_MS } from './dayview.ts'
import { keeper, scale, sizeOf } from './chart.ts'
import type { Palette } from './palette.ts'
import { block, canvas } from './pixels.ts'

type Hours = { x: number; usd: number }[]

// The row's pixels, `columns` by one cell
export function creditPixels(hours: Hours, p: Palette, columns: number) {
  const { width, height } = sizeOf(columns, 1)
  const cv = canvas(width, height)
  const at = scale(width, height, [0, 100], [0, 100])
  const tallest = Math.max(...hours.map((h) => h.usd), 0)
  for (const h of hours) {                                                           // an hour wide, a gap of 2 px between
    const x0 = at([h.x, 0])[0]
    const x1 = Math.max(x0 + 1, at([h.x + (HOUR_MS / WEEK_MS) * 100, 0])[0] - 2)
    block(cv, [x0, height - Math.max(1, (h.usd / tallest) * height)], [x1, height], p.blue)
  }
  return { rgba: base64(cv.px), width, height }
}

const kept = keeper()

// The row as an Image's source, drawn again only when a number in it changed (chart.ts)
export const creditPicture = (hours: Hours, p: Palette, columns: number): ImageSource =>
  kept([hours, p, columns], () => creditPixels(hours, p, columns))
