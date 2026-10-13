// An item's journey as a bar: one segment per stage (Build, Check, Push, Release), as long as its weight. Pure, no $.
import type { Stage } from './model.ts'
import { mix, type Cell, type Palette } from './palette.ts'

export type JourneyCell = { role: 'gap' | 'done' | 'failed' | 'fill' | 'track'; stage?: number; i?: number; len?: number; now?: true }
export type Weighed = Pick<Stage, 'state' | 'fraction' | 'weight'>

// One segment per stage, one space between; done full, the running one filled to its fraction, waiting ones a track; a
// held one (it waits for the maintainer) a track. Now is the fill's last cell (a held one's: its first), marked, not
// drawn: a cell of its own cut a gap in the bar (the maintainer, 2026-10-12: "what is the now gap?")
export function journeyShape(stages: Weighed[], columns: number): JourneyCell[] {
  const n = stages.length
  const room = Math.max(n * 2, columns - (n - 1))
  const total = stages.reduce((s, x) => s + Math.max(1, x.weight || 1), 0)
  const lens = stages.map((x) => Math.max(2, Math.round((Math.max(1, x.weight || 1) / total) * room)))
  let extra = lens.reduce((s, x) => s + x, 0) - room
  while (extra !== 0) {                                // rounding: take from or give to the longest segment
    const i = lens.indexOf(Math.max(...lens))
    lens[i] = (lens[i] || 0) - Math.sign(extra)
    extra -= Math.sign(extra)
  }
  const cells: JourneyCell[] = []
  stages.forEach((x, s) => {
    const len = lens[s] || 0
    if (s) cells.push({ role: 'gap' })
    const filled = x.state === 'running' ? Math.max(1, Math.min(len - 1, Math.round((x.fraction || 0) * len))) : 0
    for (let i = 0; i < len; i++) {
      if (x.state === 'done') cells.push({ role: 'done', stage: s, i, len })
      else if (x.state === 'failed') cells.push({ role: 'failed', stage: s })
      else if (x.state === 'running' && i < filled) cells.push({ role: 'fill', stage: s, i, len: filled, ...nowIf(i === filled - 1) })
      else cells.push({ role: 'track', stage: s, ...nowIf(x.state === 'held' && i === 0) })
    }
  })
  return cells
}

const nowIf = (yes: boolean) => (yes ? { now: true as const } : {})

// Where now is, in columns from the bar's left edge (the "now" word goes over it); null when nothing runs
export const nowAt = (shape: JourneyCell[]) => {
  const i = shape.findIndex((c) => c.now)
  return i < 0 ? null : i
}

// A light that moves along the running fill: frame by frame one cell further, then round again
function shineAt(i: number, len: number, frame: number) {
  const at = (frame % (len + 8)) - 4
  return Math.max(0, 1 - Math.abs(i - at) / 3.5)
}

const along = (c: JourneyCell) => ((c.len || 0) > 1 ? (c.i || 0) / ((c.len || 0) - 1) : 1)

export function journeyCells(shape: JourneyCell[], p: Palette, frame = 0): Cell[] {
  return shape.map((c): Cell => {
    switch (c.role) {
      case 'gap': return [' ', null, 'gap']
      case 'done': return ['━', mix(p.successLo, p.success, along(c)), 'body']
      case 'failed': return ['━', p.error, 'body']
      case 'fill': return ['━', mix(mix(p.blueLo, p.blue, along(c)), p.shine, shineAt(c.i || 0, c.len || 0, frame)), 'body']
      default: return ['━', p.track, 'body']
    }
  })
}
