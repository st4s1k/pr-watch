// The runners' session settings (specs/session-settings.md, specs/plan-build-split.md): per runner (the runner, the bug
// runner, the tools runner) two lines, plan and build, each with its sessions' model (/model's five rows with their
// version and line, models.ts) and effort (default, by size, low to max), and workflows (on or off, the build line's);
// the tools runner's build line has cloud too (on or off: its builds in a cloud session, runner/ts/cloud.ts).
// A pick from the board's model or effort dropdown of either line, or a press on workflows or cloud, shows at
// once; settingsio.ts writes state/sessions.json SETTINGS_MS after the last of a run of presses, whole, the latest
// last; runner/settings.py reads it as each session starts. Pure, no $.
import type { BoardData, SessionSetting, Settings, RunStage, StageSetting } from './model.ts'
import { rowsOf, type Versions } from './models.ts'

export type Lane = '' | 'bugs' | 'tools'
export const LANES: Lane[] = ['', 'bugs', 'tools']
export const STAGES: RunStage[] = ['plan', 'build']
export type Part = 'plan.model' | 'plan.effort' | 'build.model' | 'build.effort' | 'workflows' | 'cloud'
// The runners whose builds can run in a cloud session (the maintainer, 2026-10-16: "yes" to building in the cloud until
// the included cloud credit ends): the tools runner's; the app's two runners do not yet
export const CLOUD_LANES: Lane[] = ['tools']

// "by-size" is stored; the board says "by size (S medium, else high)"
export const EFFORTS = ['default', 'by-size', 'low', 'medium', 'high', 'xhigh', 'max']
export const BY_SIZE = 'by size (S medium, else high)'
// The plan line on Opus and the build line on Sonnet, each by size (the maintainer, 2026-10-15: "those lower models
// can be good with a good plan, and faster and cheaper", "choose apropriate efforts")
export const DEFAULT_STAGE: Record<RunStage, StageSetting> = { plan: { model: 'opus', effort: 'by-size' },
  build: { model: 'sonnet', effort: 'by-size' } }
export const DEFAULT: SessionSetting = { plan: DEFAULT_STAGE.plan, build: DEFAULT_STAGE.build, workflows: false, cloud: false }
export const SETTINGS_MS = 300

// What the board shows: the read's settings, else the defaults
export const shown = (d: BoardData | null): Settings =>
  ({ '': d?.settings?.[''] || DEFAULT, bugs: d?.settings?.bugs || DEFAULT, tools: d?.settings?.tools || DEFAULT })

// A dropdown's options: the model /model's five rows with each one's version and line (models.ts; the shut face says
// "Opus · Opus 5.5"), the effort default to max, the one set kept first when the list lacks it (a hand-set value shows
// as it is); "default" says which ("default (xhigh)": the maintainer, "devboard default should mention which default")
export function options(part: 'model' | 'effort', versions: Versions, now: string, which: string) {
  if (part === 'model') {
    const rows = rowsOf(versions, which).map((r) => ({ value: r.value, label: r.name, note: r.version + ' \u00b7 ' + r.line,
      short: (r.value === 'default' ? 'Default' : r.name) + ' \u00b7 ' + r.version }))
    return rows.some((r) => r.value === now) ? rows : [{ value: now }, ...rows]
  }
  return (EFFORTS.includes(now) ? EFFORTS : [now, ...EFFORTS]).map((value) =>
    value === 'default' ? { value, label: 'default (' + (which || 'not known yet') + ')' }
      : value === 'by-size' ? { value, label: BY_SIZE } : { value })
}

// One part set: a line's model or effort to the value picked, workflows or cloud on and off
export function changed(s: SessionSetting, part: Part, value?: string): SessionSetting {
  if (part === 'workflows') return { ...s, workflows: !s.workflows }
  if (part === 'cloud') return { ...s, cloud: !s.cloud }
  const [stage, key] = part.split('.') as [RunStage, 'model' | 'effort']
  return value ? { ...s, [stage]: { ...s[stage], [key]: value } } : s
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
