// The week as a bar: used, the track, the calendar tick and the gate's dashed tick (builds pause past the calendar
// plus the points; at 0 points the calendar tick is the mark), and the resume line's in green when it is on (the
// maintainer, 2026-10-14: "resume tick bar is missing in bar view"). Pure, no $.
import { aheadOf, gateOf, keepLine, lineOf, modeNow, ownMode, resumeOf, usedOf } from './gate.ts'
import { mix, type Cell, type Palette } from './palette.ts'
import type { Usage } from './model.ts'
import type { TextSeg } from './text.ts'

type Role = 'used' | 'tip' | 'resumemark' | 'gatemark' | 'calendar' | 'track'
type UsageCell = { role: Role; i?: number; full?: number }

// The week's tone: red once ahead by more than the gate's points, the resume line's while a wait holds (builds wait),
// amber when ahead, else green; in budget mode red while the builds wait (gate.ts gateOf); in share and work days (the
// maintainer, 2026-10-24: "Yes") red only at or past where builds stop (100 less the share kept), amber when ahead of the calendar
export const weekTone = (u: Usage) => {
  const ahead = aheadOf(u)
  const stop = ['share', 'workdays'].includes(modeNow(u)) ? keepLine(u) : null
  if (stop != null) return usedOf(u) >= stop ? 'error' : ahead > 0 ? 'warning' : 'success'
  if (ownMode(u)) return gateOf(u).waits ? 'error' : ahead > 0 ? 'warning' : 'success'
  return ahead > lineOf(u) ? 'error' : ahead > 0 ? 'warning' : 'success'
}

// The cell `i` where a fill of `used` cells ends in a half cell: a quarter of it or more is used
export const endsHalf = (used: number, i: number) => i === Math.floor(used) && used - i >= 0.25

export function usageShape(u: Usage, columns: number): UsageCell[] {
  const used = (u.week / 100) * columns
  const full = Math.floor(used)
  const at = (pct: number) => Math.min(columns - 1, Math.max(0, Math.round((pct / 100) * columns)))
  const gate = gateOf(u)
  const roles: UsageCell[] = []
  for (let i = 0; i < columns; i++) {
    if (i < full) roles.push({ role: 'used', i, full })
    else if (endsHalf(used, i) || (i === 0 && u.week > 0)) roles.push({ role: 'tip' })
    else roles.push({ role: 'track' })
  }
  if (u.calendar != null) {
    const resume = u.calendar + resumeOf(u)                   // under the pause tick: a shared cell is the pause's
    if (gate.pauses && gate.pause != null && resume < gate.pause) roles[at(resume)] = { role: 'resumemark' }
    if (gate.pauses && gate.pause != null) roles[at(gate.pause)] = { role: 'gatemark' }
    roles[at(u.calendar)] = { role: 'calendar' }
  }
  return roles
}

// The week as Raster cells: used in a green gradient (amber or red when ahead), the track, the calendar tick and the
// gate's dashed tick. `thin`: in ─ as the 5-hour window's bar, on the Usage card (the maintainer, 2026-10-09: "can you
// make something like this for the week"), in block bars with its marks whole cells (paint.ts); in text both bars are
// already one weight
export function usageCells(u: Usage, columns: number, p: Palette, thin = false): Cell[] {
  const top = p[weekTone(u)]
  const low = mix(top, p.track, 0.45)
  const [line, tip] = thin ? ['─', '╴'] : ['━', '╸']
  return usageShape(u, columns).map((c): Cell => {
    switch (c.role) {
      case 'used': return [line, mix(low, top, (c.full || 0) > 1 ? (c.i || 0) / ((c.full || 0) - 1) : 1), 'body']
      case 'tip': return [tip, top, 'body']
      case 'gatemark': return ['┇', p.warning, 'mark']
      case 'resumemark': return ['┇', p.success, 'mark']
      case 'calendar': return ['┃', p.tick, 'mark']
      default: return [line, p.track, 'body']
    }
  })
}

// The same week in text, for a surface with no Raster: one row of the bar's glyph
export function usageText(u: Usage, columns: number): TextSeg[] {
  const tone = weekTone(u)
  const look: Record<Role, TextSeg> = { used: { t: '━', c: tone }, tip: { t: '━', c: tone }, gatemark: { t: '┇', c: 'warning' }, resumemark: { t: '┇', c: 'success' },
    calendar: { t: '┃', b: true }, track: { t: '━', d: true } }
  const segs: (TextSeg & { role: Role })[] = []
  for (const c of usageShape(u, columns)) {
    const last = segs[segs.length - 1]
    if (last && last.role === c.role) last.t += look[c.role].t
    else segs.push({ ...look[c.role], role: c.role })
  }
  return segs.map(({ role, ...x }) => x)
}
