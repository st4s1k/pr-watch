// Usage: the week against the calendar, its bar with the gate's marks and a legend, when it resets, the gate's box
// and what the gate does, the 5-hour window. Narrow and calm (not ahead, not near the gate), two lines: the week's
// bar and words, then the gate. The box (gatebox.tsx) is drawn by its label (the maintainer: "I don't like the
// placement of the on-off button"); the words beside it give first, the numbers last
import type { Usage as Week } from '../model.ts'
import { gateOf } from '../gate.ts'
import { WIDTH } from '../gatebox.tsx'
import { pad, segsWidth, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { aheadOf, weekTone } from '../usagebar.ts'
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

// What the gate does: builds pause that far ahead of the calendar, and it is off from 100 - points % of the week; a
// pause point at or past that never pauses; switched off, builds never pause. The longest words that fit `room`
export function gateWords(u: Week, room = 99) {
  const g = gateOf(u)
  const ways = !g.on ? ['builds never pause', 'never pause', '']
    : g.pauses ? ['ahead · off from ' + g.off + ' %', 'ahead · off ' + g.off + ' %', 'ahead', '']
      : ['ahead · no pause (off from ' + g.off + ' %)', 'ahead · no pause, off ' + g.off + ' %', 'ahead · no pause', 'ahead', '']
  return ways.find((w) => textWidth(w) <= room) || ''
}

// The week's legend: used, the calendar, then what the gate does, in words that fit `w`
function legendEntries(u: Week, w: number): TextSeg[][] {
  const g = gateOf(u)
  const noPause = [' no pause this week: the gate is off from ' + g.off + ' %', ' no pause: the gate is off from ' + g.off + ' %',
    ' no pause, off from ' + g.off + ' %'].find((t) => textWidth(t) + 1 <= w) || ' no pause'
  return [[{ t: '━', c: weekTone(u) }, { t: ' used', c: 'inactive' }],
    ...(u.calendar != null ? [[{ t: '┃', b: true }, { t: ' calendar ' + u.calendar + ' %', c: 'inactive' as const }]] : []),
    ...(!g.on ? [[{ t: 'gate off: builds never pause', c: 'inactive' as const }]]
      : g.pauses ? [[{ t: '┇', c: 'warning' as const }, { t: ' builds pause at ' + g.pause + ' %', c: 'warning' as const }],
        [{ t: '┊', c: 'inactive' as const }, { t: ' off from ' + g.off + ' %', c: 'inactive' as const }]]
        : [[{ t: '┊', c: 'inactive' as const }, { t: noPause, c: 'inactive' as const }]])]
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

export function Usage({ usage: u, width, grow }: { usage?: Week | null; width: number; grow?: boolean }) {
  const iw = inside(width)
  if (!u) {
    return (
      <BoardCard key="usage" width={width} grow={grow}>
        <Eyebrow key="u-h" width={iw} title="Usage this week" />
        <Line key="u-none" width={iw} segs={[{ t: 'usage.py gave nothing', c: 'warning' }]} />
      </BoardCard>
    )
  }
  const about = u.estimated ? '≈ ' : ''
  const kv = (key: string, k: string, v: TextSeg[]) => <Line key={key} width={iw} segs={[{ t: k, c: 'inactive' }]} right={v} />
  const resets = u.window_resets && u.window_resets !== 'none open' ? ' · resets ' + u.window_resets : ''
  return (
    <BoardCard key="usage" width={width} grow={grow}>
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

// The calm week in one line: its bar, %, pace, the calendar and where builds pause; the words first, the bar the rest
export function UsageLine({ usage: u, width }: { usage: Week; width: number }) {
  const g = gateOf(u)
  const words: TextSeg[] = [{ t: '  ' + u.week + ' %', b: true }, { t: '  ' + paceWords(u), c: weekTone(u) },
    { t: (u.calendar != null ? ' · calendar ' + u.calendar + ' %' : '') + (g.pauses ? ' · pause at ' + g.pause + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, width - 8 - segsWidth(words)))
  return <BoardLine key="usage" width={width}
    segs={[{ t: pad('USAGE', 8), d: true, b: true }, { key: 'week', columns: bar, draw: { kind: 'usage', usage: u } }, ...words]} />
}

export function GateLine({ usage: u, width }: { usage: Week; width: number }) {
  return <BoardLine key="u-gate" width={width}
    segs={[{ t: pad('GATE', 8), d: true, b: true }, gateBox(u), { t: gateWords(u, width - 8 - WIDTH - 2), c: 'inactive' }]} />
}
