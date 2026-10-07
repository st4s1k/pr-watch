// Usage: the week against the pace line, its bar with the gate's marks and a legend, when it resets, the gate's box
// and what the gate does, the 5-hour window. Narrow and calm (not ahead, not near the gate), two lines: the week's
// bar and words, then the gate. The box (gatebox.tsx) is drawn by its label (the maintainer: "I don't like the
// placement of the on-off button"); the words beside it give first, the numbers last
import type { Usage as Week } from '../model.ts'
import { aheadOf, gateOf, gateParts } from '../gate.ts'
import { WIDTH } from '../gatebox.tsx'
import { pad, segsWidth, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { weekTone } from '../usagebar.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { Painted } from '../ui/Painted.tsx'

// The gate's switch and points, a Client of its own
function gateBox(u: Week): Seg {
  const { Client } = drawing().el
  return { element: <Client key="gate-box" module="../gatebox.tsx" props={{ points: u.gate_points, on: u.gate_on !== false }} width={WIDTH} />, columns: WIDTH }
}

// What the gate does: "on pace · no pause from Sun 20:00", or "2 % ahead · on pace again about Thu 14:20 · no pause
// from Sun 20:00"; switched off, builds never pause. The most parts that fit `room`, the first part first
export function gateWords(u: Week, room = 99) {
  const parts = gateParts(u)
  const ways = !gateOf(u).on ? ['builds never pause', 'never pause', ''] : [...parts.map((_, i) => parts.slice(0, parts.length - i).join(' · ')), '']
  return ways.find((w) => textWidth(w) <= room) || ''
}

// The week's legend: used, the calendar, then where builds pause and from when they never do, in words that fit `w`
function legendEntries(u: Week, w: number): TextSeg[][] {
  const g = gateOf(u)
  const free = ["no pause in the week's last 12 h", 'no pause in the last 12 h', 'no pause now'].find((t) => textWidth(t) <= w) || 'no pause'
  const pause = !g.pauses ? []
    : u.gate_points > 0 ? [[{ t: '┇', c: 'warning' as const }, { t: ' builds pause at ' + g.pause + ' %', c: 'warning' as const }]]
      : [[{ t: 'builds pause past the calendar', c: 'warning' as const }]]
  return [[{ t: '━', c: weekTone(u) }, { t: ' used', c: 'inactive' }],
    ...(u.calendar != null ? [[{ t: '┃', b: true }, { t: ' calendar ' + u.calendar + ' %', c: 'inactive' as const }]] : []),
    ...(!g.on ? [[{ t: 'gate off: builds never pause', c: 'inactive' as const }]]
      : u.gate_free ? [[{ t: free, c: 'inactive' as const }]]
        : [...pause, ...(u.gate_opens ? [[{ t: 'no pause from ' + u.gate_opens, c: 'inactive' as const }]] : [])])]
}

// The legend's entries three spaces apart, on a second line when they do not fit on one
function legend(entries: TextSeg[][], w: number) {
  const rows: TextSeg[][] = [[]]
  for (const e of entries) {
    const at = rows[rows.length - 1] || []
    if (at.length && segsWidth(at) + 3 + segsWidth(e) > w) rows.push([...e])
    else rows[rows.length - 1] = at.length ? [...at, { t: '   ' }, ...e] : [...e]
  }
  return rows.map((segs, i) => <Line key={'u-legend' + i} width={w} segs={segs} />)
}

const paceWords = (u: Week) => {
  const ahead = aheadOf(u)
  return ahead > 0 ? ahead + ' % ahead' : 'on pace' + (/behind/.test(u.pace) ? ' · ' + parseInt(u.pace, 10) + ' % behind' : '')
}

// Calm: not ahead of the calendar, and not within two points of where builds pause
export const calm = (u: Week) => aheadOf(u) <= 0 && (u.calendar == null || u.week < u.calendar + u.gate_points - 2)

export function Usage({ usage: u, width }: { usage?: Week | null; width: number }) {
  const iw = inside(width)
  if (!u) {
    return (
      <BoardCard key="usage" width={width}>
        <Eyebrow key="u-h" width={iw} title="Usage this week" />
        <Line key="u-none" width={iw} segs={[{ t: 'usage.py gave no numbers yet.', c: 'warning' }]} />
      </BoardCard>
    )
  }
  const about = u.estimated ? '≈ ' : ''
  const kv = (key: string, k: string, v: TextSeg[]) => <Line key={key} width={iw} segs={[{ t: k, c: 'inactive' }]} right={v} />
  const resets = u.window_resets && u.window_resets !== 'none open' ? ' · resets ' + u.window_resets : ''
  return (
    <BoardCard key="usage" width={width}>
      <Eyebrow key="u-h" width={iw} title="Usage this week" />
      <Line key="u-pct" width={iw} segs={[{ t: about + u.week + ' %', b: true }, { t: '  ' }, { t: paceWords(u), c: weekTone(u), b: true }]} />
      <Painted key="week" columns={iw} draw={{ kind: 'usage', usage: u }} />
      {legend(legendEntries(u, iw), iw)}
      <Gap key="u-gap" />
      {kv('u-resets', 'Resets', [{ t: u.week_resets || '–' }])}
      <Line key="u-gate" width={iw} segs={[{ t: pad('Gate', 7), c: 'inactive' }, gateBox(u),
        { t: gateWords(u, iw - 7 - WIDTH - 2), c: u.gate_on === false ? 'inactive' : undefined }]} />
      <Gap key="u-gap2" />
      {kv('u-win', '5-hour window', [{ t: about + u.window + ' %', b: true }, { t: resets, c: 'inactive' }])}
      <Painted key="window" columns={iw} draw={{ kind: 'mini', fraction: u.window / 100 }} />
    </BoardCard>
  )
}

// The calm week in one line: its bar, %, pace, the calendar and where builds pause (with points); the words first, the
// bar the rest
export function UsageLine({ usage: u, width }: { usage: Week; width: number }) {
  const g = gateOf(u)
  const words: TextSeg[] = [{ t: '  ' + u.week + ' %', b: true }, { t: '  ' + paceWords(u), c: weekTone(u) },
    { t: (u.calendar != null ? ' · calendar ' + u.calendar + ' %' : '') + (g.pauses && u.gate_points > 0 ? ' · pause at ' + g.pause + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, width - 8 - segsWidth(words)))
  return <BoardLine key="usage" width={width}
    segs={[{ t: pad('USAGE', 8), d: true, b: true }, { key: 'week', columns: bar, draw: { kind: 'usage', usage: u } }, ...words]} />
}

export function GateLine({ usage: u, width }: { usage: Week; width: number }) {
  return <BoardLine key="u-gate" width={width}
    segs={[{ t: pad('GATE', 8), d: true, b: true }, gateBox(u), { t: gateWords(u, width - 8 - WIDTH - 2), c: 'inactive' }]} />
}
