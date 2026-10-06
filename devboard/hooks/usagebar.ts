// The week as a bar: used, the track, the calendar tick, the gate's dashed tick (builds pause at calendar + points),
// and from 100 - points to the end the off stretch, where the gate is off, with a mark at its start. What was used is
// drawn over the off stretch. Pure, no $.
import { gateOf } from './gate.ts'
import { mix, type Cell, type Palette } from './palette.ts'
import type { Usage } from './model.ts'
import type { TextSeg } from './text.ts'

type Role = 'used' | 'tip' | 'off' | 'offmark' | 'gatemark' | 'calendar' | 'track'
type UsageCell = { role: Role; i?: number; full?: number }

// How far ahead of the calendar the week runs, in points (0 on pace or behind)
export const aheadOf = (u: Pick<Usage, 'pace'>) => (/ahead/.test(u.pace || '') ? parseInt(u.pace, 10) : 0)
// The week's tone: red once ahead by the gate's points or more, amber when ahead, else green
export const weekTone = (u: Usage) => {
  const ahead = aheadOf(u)
  return ahead >= u.gate_points ? 'error' : ahead > 0 ? 'warning' : 'success'
}

export function usageShape(u: Usage, columns: number): UsageCell[] {
  const used = (u.week / 100) * columns
  const full = Math.floor(used)
  const at = (pct: number) => Math.min(columns - 1, Math.max(0, Math.round((pct / 100) * columns)))
  const gate = gateOf(u)
  const offFrom = gate.on ? gate.off : null
  const roles: UsageCell[] = []
  for (let i = 0; i < columns; i++) {
    if (i < full) roles.push({ role: 'used', i, full })
    else if ((i === full && used - full >= 0.25) || (i === 0 && u.week > 0)) roles.push({ role: 'tip' })
    else if (offFrom != null && i >= at(offFrom)) roles.push({ role: 'off' })
    else roles.push({ role: 'track' })
  }
  if (offFrom != null && at(offFrom) >= Math.ceil(used)) roles[at(offFrom)] = { role: 'offmark' }
  if (u.calendar != null) {
    if (gate.pauses && gate.pause != null) roles[at(gate.pause)] = { role: 'gatemark' }
    roles[at(u.calendar)] = { role: 'calendar' }
  }
  return roles
}

// The week as Raster cells: used in a green gradient (amber or red when ahead), the track, the off stretch fainter
// and dashed, its mark, the calendar tick and the gate's dashed tick
export function usageCells(u: Usage, columns: number, p: Palette): Cell[] {
  const top = p[weekTone(u)]
  const low = mix(top, p.track, 0.45)
  return usageShape(u, columns).map((c): Cell => {
    switch (c.role) {
      case 'used': return ['━', mix(low, top, (c.full || 0) > 1 ? (c.i || 0) / ((c.full || 0) - 1) : 1), 'body']
      case 'tip': return ['╸', top, 'body']
      case 'off': return ['╌', mix(p.faint, p.track, 0.35), 'dash']
      case 'offmark': return ['┊', p.faint, 'mark']
      case 'gatemark': return ['┇', p.warning, 'mark']
      case 'calendar': return ['┃', p.tick, 'mark']
      default: return ['━', p.track, 'body']
    }
  })
}

// The same week in text, for a surface with no Raster: one row of the bar's glyph
export function usageText(u: Usage, columns: number): TextSeg[] {
  const tone = weekTone(u)
  const look: Record<Role, TextSeg> = { used: { t: '━', c: tone }, tip: { t: '━', c: tone }, off: { t: '╌', d: true },
    offmark: { t: '┊', c: 'inactive' }, gatemark: { t: '┇', c: 'warning' }, calendar: { t: '┃', b: true }, track: { t: '━', d: true } }
  const segs: (TextSeg & { role: Role })[] = []
  for (const c of usageShape(u, columns)) {
    const last = segs[segs.length - 1]
    if (last && last.role === c.role) last.t += look[c.role].t
    else segs.push({ ...look[c.role], role: c.role })
  }
  return segs.map(({ role, ...x }) => x)
}
