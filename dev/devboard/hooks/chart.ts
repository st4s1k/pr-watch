// What the Usage card's two pictures share (the week, weekchart.ts; the day, daychart.ts): their rows, a cell's
// pixels, the picture's size, where a number lands in it, a line cut to its height, and a picture kept until a number
// in it changes. Pure, no $.
import type { ImageSource } from 'claude-code'
import type { Point } from './pixels.ts'

export const CHART_ROWS = 6                            // a picture's height, in rows
export const CELL = { x: 16, y: 32 }                   // a cell's pixels: twice a cell of 8 by 16, for a sharp line
const MOST = 2048                                      // the widest picture an Image takes
const EDGE = 6                                         // room at the edges for the dot

export type At = [number, number]                      // x in % of the week's time, y in % of the week used

// A picture `columns` by `rows` cells, in pixels
export const sizeOf = (columns: number, rows: number) => ({ width: Math.min(MOST, columns * CELL.x), height: rows * CELL.y })

// Where a number lands in a picture `width` by `height`: x from `xs[0]` (the left edge) to `xs[1]`, y from `ys[0]`
// (the foot) to `ys[1]`, kept within them
export function scale(width: number, height: number, xs: [number, number], ys: [number, number]) {
  const within = (n: number, [a, b]: [number, number]) => (Math.max(a, Math.min(b, n)) - a) / (b - a)
  return ([x, y]: At): Point => [EDGE + within(x, xs) * (width - 1 - 2 * EDGE), height - 1 - EDGE - within(y, ys) * (height - 1 - 2 * EDGE)]
}

// The part of the line from `a` to `b` within the heights `ys`, so a line that leaves the chart keeps its slope; null
// when none of it is
export function clip([[x0, y0], [x1, y1]]: [At, At], [lo, hi]: [number, number]): [At, At] | null {
  const at = (t: number): At => [x0 + t * (x1 - x0), y0 + t * (y1 - y0)]
  if (y0 === y1) return y0 >= lo && y0 <= hi ? [[x0, y0], [x1, y1]] : null
  const [t0, t1] = [(lo - y0) / (y1 - y0), (hi - y0) / (y1 - y0)]
  const [from, to] = [Math.max(0, Math.min(t0, t1)), Math.min(1, Math.max(t0, t1))]
  return from <= to ? [at(from), at(to)] : null
}

// A picture drawn again only when a number in it changed: a redraw of the pane gives the same source, which sends the
// terminal nothing. `still`: the last one stays whatever changed, while the gate's box is being pressed (a picture is
// about 1.6 MB to the terminal; the maintainer, 2026-10-14: "there's a long delay between clicking the arrow on the
// pause gate and the state changing")
export function keeper() {
  let last: { key: string; source: ImageSource } | null = null
  return (numbers: unknown[], draw: () => ImageSource, still = false) => {
    if (still && last) return last.source
    const key = JSON.stringify(numbers)
    if (last?.key !== key) last = { key, source: draw() }
    return last.source
  }
}
