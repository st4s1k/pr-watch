// The usage gate: what it does this week, and the board's writes of it. Pure, no $: input.ts writes, register.tsx reads.
// gate.json holds { points } (on) or { points, on: false } (off); usage.py reads it before every build. Builds pause
// `points` ahead of the calendar, and the gate is off from 100 - points % of the week.
import type { Timer } from 'claude-code'
import type { BoardData, Usage } from './model.ts'

export type GateValue = { points: number; on: boolean }

// What the gate does this week: on (true unless gate.json says false), where builds would pause (calendar + points)
// and where it is off (100 - points); a pause point at or past the off point never pauses (usage.py: a pause needs
// used > calendar + points and used + a build < 100 - points)
export function gateOf(u: Pick<Usage, 'gate_on' | 'gate_points' | 'calendar'>) {
  const on = u.gate_on !== false
  const off = u.gate_points != null ? 100 - u.gate_points : null
  const pause = u.calendar != null && u.gate_points != null ? u.calendar + u.gate_points : null
  return { on, off, pause, pauses: on && pause != null && off != null && pause < off && pause <= 100 }
}

// The gate as its box set it, and its writes: GATE_MS after the last of a run of presses, one at a time, the latest
// last. `seq` counts the presses, `written` the last one on disk
export const GATE_MS = 300
export const gate = {
  want: null as GateValue | null,
  seq: 0,
  written: 0,
  writing: null as Promise<void> | null,
  timer: null as Timer | null,
}

// The box's value is on disk and no write runs
export const gateSettled = () => gate.want != null && gate.written === gate.seq && !gate.writing

// The board's data with the box's gate in it
export const withGate = (d: BoardData | null, g: GateValue): BoardData | null =>
  (d && d.usage ? { ...d, usage: { ...d.usage, gate_points: g.points, gate_on: g.on, gate_open_from_used: 100 - g.points } } : d)

// A read of progress.py that began before the box's last write landed says the old gate: the box's value stays the
// truth. Once a read began and ended with the box's value on disk, the read is the truth again
export function afterRead(d: BoardData, settledAtStart: boolean): BoardData {
  if (gate.want != null && !(settledAtStart && gateSettled())) return withGate(d, gate.want) || d
  gate.want = null
  return d
}

export const gateJson = (want: GateValue) => JSON.stringify(want.on ? { points: want.points } : { points: want.points, on: false })
