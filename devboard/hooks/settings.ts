// The runners' session settings (specs/session-settings.md): per runner its sessions' model (Claude Code's own list,
// /config's model row, never typed in), effort (low to max) and workflows (on or off). A press on the board moves one
// part to its next value and shows it at once; settingsio.ts writes state/sessions.json SETTINGS_MS after the last of
// a run of presses, whole, the latest last; runner/settings.py reads it as each session starts. Pure, no $.
import type { BoardData, SessionSetting, Settings } from './model.ts'

export type Lane = '' | 'bugs'
export type Part = 'model' | 'effort' | 'workflows'

export const EFFORTS = ['low', 'medium', 'high', 'xhigh', 'max']
export const DEFAULT: SessionSetting = { model: 'default', effort: 'xhigh', workflows: false }
export const SETTINGS_MS = 300

// What the board shows: the read's settings, else the defaults
export const shown = (d: BoardData | null): Settings => ({ '': d?.settings?.[''] || DEFAULT, bugs: d?.settings?.bugs || DEFAULT })

// The value after `value` in `values`, round again at the end; the first when it is not one of them
const after = (values: string[], value: string) => values[(values.indexOf(value) + 1) % values.length] || value

// One part moved on: the model through Claude Code's list (`models`), the effort low to max, workflows on and off
export function moved(s: SessionSetting, part: Part, models: string[]): SessionSetting {
  if (part === 'model') return { ...s, model: after(models.length ? models : [DEFAULT.model], s.model) }
  if (part === 'effort') return { ...s, effort: after(EFFORTS, s.effort) }
  return { ...s, workflows: !s.workflows }
}

// The settings the board's presses set, and their writes: `seq` counts the presses, `written` the last one on disk
export const pending = { want: null as Settings | null, seq: 0, written: 0, writing: null as Promise<void> | null }

export function press(d: BoardData | null, lane: Lane, part: Part, models: string[]) {
  const now = pending.want || shown(d)
  pending.want = { ...now, [lane]: moved(now[lane], part, models) }
  pending.seq += 1
  return d ? { ...d, settings: pending.want } : d
}

export const settingsSettled = () => pending.want != null && pending.written === pending.seq && !pending.writing

// A read that began before the last write landed says the old settings: the presses stay the truth until a read
// began and ended with them on disk
export function settingsAfterRead(d: BoardData, settledAtStart: boolean): BoardData {
  if (pending.want != null && !(settledAtStart && settingsSettled())) return { ...d, settings: pending.want }
  pending.want = null
  return d
}

export const settingsJson = (s: Settings) => JSON.stringify(s, null, 1) + '\n'
