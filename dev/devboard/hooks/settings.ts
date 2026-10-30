// The runners' session settings (specs/session-settings.md, specs/plan-build-split.md): per runner (the runner, the bug
// runner, the tests runner, the tools runner) two lines, plan and build, each with its sessions' model (/model's five rows with their
// version and line, models.ts) and effort (default, by size, low to max), and workflows (on or off, the build line's);
// and its source, a radio (the subscription, the API credit, a cloud session, runner/ts/cloud.ts, or Antigravity,
// runner/ts/agy.ts). Each but the subscription has a master switch at the card's foot: off, no runner uses that source (inEffect).
// A pick from the board's model or effort dropdown of either line, or a press on workflows or a source, shows at
// once; settingsio.ts has run-queue.sh set-setting write each one to state/sessions.json SETTINGS_MS after the last of
// a run of presses (runner/ts/settingwrite.mjs, the file's one writer); run-queue.sh settings reads it as each session
// starts. Pure, no $.
import type { BoardData, SessionSetting, Settings, RunStage, Source, StageSetting } from './model.ts'
import { RUNNERS, type RunnerEnv } from './reader/lanetable.ts'
import { rowsOf, type Versions } from './models.ts'

export type Lane = RunnerEnv
export const LANES: Lane[] = RUNNERS.map((r) => r.env)       // the runners' keys here (lanetable.ts)
export const STAGES: RunStage[] = ['plan', 'build']
export type Part = 'plan.model' | 'plan.effort' | 'build.model' | 'build.effort' | 'workflows' | 'source'
export const SOURCES: Source[] = ['subscription', 'api', 'cloud', 'antigravity']

// "by-size" is stored; the board says "by size (S medium, else high)"
export const EFFORTS = ['default', 'by-size', 'low', 'medium', 'high', 'xhigh', 'max']
export const BY_SIZE = 'by size (S medium, else high)'
// The plan line on Opus and the build line on Sonnet, each by size (the maintainer, 2026-10-15: "those lower models
// can be good with a good plan, and faster and cheaper", "choose apropriate efforts")
export const DEFAULT_STAGE: Record<RunStage, StageSetting> = { plan: { model: 'opus', effort: 'by-size' },
  build: { model: 'sonnet', effort: 'by-size' } }
export const DEFAULT: SessionSetting = { plan: DEFAULT_STAGE.plan, build: DEFAULT_STAGE.build, workflows: false, source: 'api' }
export const SETTINGS_MS = 300

// What the board shows: the read's settings, else the defaults
export const shown = (d: BoardData | null): Settings =>
  ({ '': d?.settings?.[''] || DEFAULT, bugs: d?.settings?.bugs || DEFAULT, testfix: d?.settings?.testfix || DEFAULT,
    tools: d?.settings?.tools || DEFAULT, rust: d?.settings?.rust || DEFAULT })

// A dropdown's options: the model /model's five rows with each one's version and line (models.ts; the shut face says
// "Opus 5.5"), the effort default to max, the one set kept first when the list lacks it (a hand-set value shows
// as it is); "default" says which ("default (xhigh)": the maintainer, "devboard default should mention which default")
export function options(part: 'model' | 'effort', versions: Versions, now: string, which: string) {
  if (part === 'model') {
    const rows = rowsOf(versions, which).map((r) => ({ value: r.value, label: r.name, note: r.version + ' \u00b7 ' + r.line,
      short: (r.value === 'default' ? 'Default \u00b7 ' : '') + r.version }))
    return rows.some((r) => r.value === now) ? rows : [{ value: now }, ...rows]
  }
  return (EFFORTS.includes(now) ? EFFORTS : [now, ...EFFORTS]).map((value) =>
    value === 'default' ? { value, label: 'default (' + (which || 'not known yet') + ')' }
      : value === 'by-size' ? { value, label: BY_SIZE, short: 'by size: S medium, else high' } : { value })
}

// What a runner's sessions really run on: its pick, the subscription while the pick's master switch is off
export const inEffect = (pick: Source, api: boolean, cloud: boolean, agy = false): Source =>
  pick === 'subscription' || ({ api, cloud, antigravity: agy }[pick]) ? pick : 'subscription'

// Antigravity can run at <now>: its master switch is on and no refusal wait is ahead (state/antigravity-until, seconds
// since 1970); the runners' settings tool says the same (runner/ts/antigravity.mjs)
export const agyRuns = (d: BoardData | null | undefined, now: Date) =>
  !!d?.antigravity_on && !((d.antigravity_until ?? 0) * 1000 > now.getTime())

// A runner's lane is on Antigravity at <now>: its pick, with Antigravity able to run; it spends none of the Claude week
export const onAgy = (d: BoardData | null | undefined, lane: Lane, now: Date) =>
  inEffect(shown(d ?? null)[lane].source, !!d?.api_credit, !!d?.cloud_on, agyRuns(d, now)) === 'antigravity'

// One part set: a line's model or effort to the value picked, workflows on and off, the source picked
export function changed(s: SessionSetting, part: Part, value?: string): SessionSetting {
  if (part === 'workflows') return { ...s, workflows: value === undefined ? !s.workflows : value === 'true' }
  if (part === 'source') return SOURCES.includes(value as Source) ? { ...s, source: value as Source } : s
  const [stage, key] = part.split('.') as [RunStage, 'model' | 'effort']
  return value ? { ...s, [stage]: { ...s[stage], [key]: value } } : s
}

// The settings the board's presses set, and their writes: `seq` counts the presses, `written` the last one on disk
// and `changes` the presses not yet handed to run-queue.sh set-setting (the file's one writer)
export type Change = { lane: Lane; part: Part; value: string }
export const pending = { want: null as Settings | null, seq: 0, written: 0, writing: null as Promise<void> | null,
  changes: [] as Change[] }

export function press(d: BoardData | null, lane: Lane, part: Part, value?: string) {
  const now = pending.want || shown(d)
  pending.want = { ...now, [lane]: changed(now[lane], part, value) }
  if (part === 'workflows' || value) pending.changes.push({ lane, part, value: part === 'workflows' ? String(!now[lane].workflows) : value! })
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

