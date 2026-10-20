// A small RGBA canvas the board draws its pictures on (the Usage card's week and day, weekchart.ts, daychart.ts): a
// line, a dashed line (through points too), an upright line, the area under a line, a block, a dot, a ring. Clear where nothing is drawn, so the
// terminal's background shows through. Pure, no $.
import type { Rgb } from './palette.ts'

export type Canvas = { width: number; height: number; px: Uint8Array }
export type Point = [number, number]                  // x and y in pixels, y from the top

export const canvas = (width: number, height: number): Canvas => ({ width, height, px: new Uint8Array(width * height * 4) })

// One pixel: `alpha` of `c` over what is there
export function plot(cv: Canvas, x: number, y: number, c: Rgb, alpha = 1) {
  const [px, py] = [Math.round(x), Math.round(y)]
  if (px < 0 || py < 0 || px >= cv.width || py >= cv.height) return
  const i = (py * cv.width + px) * 4
  const below = (cv.px[i + 3] || 0) / 255
  const out = alpha + below * (1 - alpha)
  const over = (now: number, was: number) => Math.round((now * alpha + was * below * (1 - alpha)) / out)
  cv.px[i] = over(c.r, cv.px[i] || 0)
  cv.px[i + 1] = over(c.g, cv.px[i + 1] || 0)
  cv.px[i + 2] = over(c.b, cv.px[i + 2] || 0)
  cv.px[i + 3] = Math.round(out * 255)
}

// A round spot `r` pixels wide around a point
function spot(cv: Canvas, x: number, y: number, r: number, c: Rgb) {
  for (let dy = -Math.ceil(r); dy <= Math.ceil(r); dy++) {
    for (let dx = -Math.ceil(r); dx <= Math.ceil(r); dx++) if (dx * dx + dy * dy <= r * r) plot(cv, x + dx, y + dy, c)
  }
}

// A line through the points, `thick` pixels wide; dashed, `dash` pixels drawn then as many left out, the dashes going on
// across the points
export function dashed(cv: Canvas, points: Point[], c: Rgb, thick = 1, dash = 0) {
  let walked = 0
  points.slice(1).forEach(([x1, y1], i) => {
    const [x0, y0] = points[i] as Point
    const length = Math.hypot(x1 - x0, y1 - y0)
    const steps = Math.max(1, Math.ceil(length * 2))
    for (let s = 0; s <= steps; s++) {
      if (dash && Math.floor((walked + (s / steps) * length) / dash) % 2) continue
      spot(cv, x0 + ((x1 - x0) * s) / steps, y0 + ((y1 - y0) * s) / steps, thick / 2, c)
    }
    walked += length
  })
}

// A line `thick` pixels wide; dashed, `dash` pixels drawn then as many left out
export const line = (cv: Canvas, a: Point, b: Point, c: Rgb, thick = 1, dash = 0) => dashed(cv, [a, b], c, thick, dash)

// Lines through every point, one after the other
export function polyline(cv: Canvas, points: Point[], c: Rgb, thick = 1) {
  points.slice(1).forEach((p, i) => line(cv, points[i] as Point, p, c, thick))
}

// The area between a line through `points` (left to right) and the row `floor`, `alpha` of `c`
export function area(cv: Canvas, points: Point[], floor: number, c: Rgb, alpha: number) {
  points.slice(1).forEach(([x1, y1], i) => {
    const [x0, y0] = points[i] as Point
    for (let x = Math.round(x0); x < Math.round(x1); x++) {
      const top = x1 === x0 ? y1 : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)
      for (let y = Math.round(top); y <= floor; y++) plot(cv, x, y, c, alpha)
    }
  })
}

// A block from `x0` to `x1` and from `top` down to `foot`, `alpha` of `c`: every row it touches, so a height under a
// pixel still shows; none when they meet
export function block(cv: Canvas, [x0, top]: Point, [x1, foot]: Point, c: Rgb, alpha = 1) {
  if (foot <= top) return
  for (let y = Math.floor(top); y < Math.ceil(foot); y++) for (let x = Math.round(x0); x <= Math.round(x1); x++) plot(cv, x, y, c, alpha)
}

// A filled dot `r` pixels round
export const dot = (cv: Canvas, [x, y]: Point, r: number, c: Rgb) => spot(cv, x, y, r, c)

// A ring `r` pixels round, its edge `thick` pixels wide
export function ring(cv: Canvas, [x, y]: Point, r: number, thick: number, c: Rgb) {
  const [inner, outer] = [r - thick / 2, r + thick / 2]
  for (let dy = -Math.ceil(outer); dy <= Math.ceil(outer); dy++) {
    for (let dx = -Math.ceil(outer); dx <= Math.ceil(outer); dx++) {
      const d = Math.hypot(dx, dy)
      if (d >= inner && d <= outer) plot(cv, x + dx, y + dy, c)
    }
  }
}

// A line across at `y` from `left` to `right`, one pixel high, `alpha` of `c`; dashed as upright
export function across(cv: Canvas, y: number, left: number, right: number, c: Rgb, alpha = 1, dash = 0) {
  for (let x = Math.round(left); x <= Math.round(right); x++) if (!dash || Math.floor((x - Math.round(left)) / dash) % 2 === 0) plot(cv, x, y, c, alpha)
}

// An upright line at `x` from `top` down to `foot`, one pixel wide, `alpha` of `c`; dotted, `dash` pixels drawn then
// as many left out
export function upright(cv: Canvas, x: number, top: number, foot: number, c: Rgb, alpha = 1, dash = 0) {
  for (let y = Math.round(top); y <= Math.round(foot); y++) if (!dash || Math.floor((y - Math.round(top)) / dash) % 2 === 0) plot(cv, x, y, c, alpha)
}
