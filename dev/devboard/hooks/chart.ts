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

// A picture `columns` by `rows` cells, in pixels. Past the widest picture it shrinks in both ways, keeping the cells' shape:
// the terminal scales it to fill its box and clips what overflows, so a picture too flat for its box lost its top (the
// maintainer, 2026-10-28: "the top looks cut off")
export function sizeOf(columns: number, rows: number) {
  const k = Math.min(1, MOST / (columns * CELL.x))
  return { width: Math.round(columns * CELL.x * k), height: Math.round(rows * CELL.y * k) }
}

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

// A path's height at `x`, from the points around it (the first or the last one outside them)
export function heightAt(path: At[], x: number) {
  const after = path.findIndex(([px]) => px >= x)
  if (after < 0) return path[path.length - 1]![1]
  if (after === 0) return path[0]![1]
  const [[x0, y0], [x1, y1]] = [path[after - 1]!, path[after]!]
  return x1 === x0 ? y1 : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)
}

// The part of a path from x `a` to x `b`: the points within them and the ends where it crosses them; [] when it has none there
export function cutAt(path: At[], a: number, b: number): At[] {
  if (!path.length || path[path.length - 1]![0] < a || path[0]![0] > b || a >= b) return []
  const [lo, hi] = [Math.max(a, path[0]![0]), Math.min(b, path[path.length - 1]![0])]
  return [[lo, heightAt(path, lo)], ...path.filter(([x]) => x > lo && x < hi), [hi, heightAt(path, hi)]]
}

// The runs of a path within the heights `ys`, each a path (a segment that leaves the chart is cut where it leaves, as clip)
export function clipPath(path: At[], ys: [number, number]): At[][] {
  const runs: At[][] = []
  path.slice(1).forEach((q, i) => {
    const part = clip([path[i]!, q], ys)
    if (!part) return
    const run = runs[runs.length - 1]
    const last = run?.[run.length - 1]
    if (run && last && last[0] === part[0][0] && last[1] === part[0][1]) run.push(part[1])
    else runs.push([part[0], part[1]])
  })
  return runs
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
