// The runners' session settings (specs/session-settings.md): per runner (the runner, the bug runner, the tools
// runner) its sessions' model (Claude Code's own list, /config's model row, never typed in), effort (default, low to
// max) and workflows (on or off). A pick from the board's model or effort dropdown, or a press on workflows, shows at
// once; settingsio.ts writes state/sessions.json SETTINGS_MS after the last of a run of presses, whole, the latest
// last; runner/settings.py reads it as each session starts. Pure, no $.
import type { BoardData, SessionSetting, Settings } from './model.ts'

export type Lane = '' | 'bugs' | 'tools'
export const LANES: Lane[] = ['', 'bugs', 'tools']
export type Part = 'model' | 'effort' | 'workflows'

export const EFFORTS = ['default', 'low', 'medium', 'high', 'xhigh', 'max']
export const DEFAULT: SessionSetting = { model: 'default', effort: 'default', workflows: false }
export const SETTINGS_MS = 300

// What the board shows: the read's settings, else the defaults
export const shown = (d: BoardData | null): Settings =>
  ({ '': d?.settings?.[''] || DEFAULT, bugs: d?.settings?.bugs || DEFAULT, tools: d?.settings?.tools || DEFAULT })

// A dropdown's options: the model from Claude Code's list (`models`), the effort default to max, the one set kept
// first when the list lacks it (not read yet, or gone from it); "default" says which ("default (Opus 5.5)", "default
// (xhigh)": the maintainer, "devboard default should mention which default", "why isn't the effort showing default")
export function options(part: 'model' | 'effort', models: string[], now: string, which: string) {
  const values = part === 'effort' ? EFFORTS : models.length ? models : [DEFAULT.model]
  return (values.includes(now) ? values : [now, ...values])
    .map((value) => (value === 'default' ? { value, label: 'default (' + (which || 'not known yet') + ')' } : { value }))
}

// One part set: the model or the effort to the value picked, workflows on and off
export function changed(s: SessionSetting, part: Part, value?: string): SessionSetting {
  if (part === 'workflows') return { ...s, workflows: !s.workflows }
  return value ? { ...s, [part]: value } : s
}

// The settings the board's presses set, and their writes: `seq` counts the presses, `written` the last one on disk
export const pending = { want: null as Settings | null, seq: 0, written: 0, writing: null as Promise<void> | null }

export function press(d: BoardData | null, lane: Lane, part: Part, value?: string) {
  const now = pending.want || shown(d)
  pending.want = { ...now, [lane]: changed(now[lane], part, value) }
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
