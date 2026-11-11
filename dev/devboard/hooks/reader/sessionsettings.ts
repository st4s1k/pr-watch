// The runners' session settings as the board set them (state/sessions.json; the runner's settings tool,
// board-window/src/session/settingsline.rs, reads the same file as each session starts): each lane's plan and build line (model and effort), workflows and source, each part checked; what is not
// right is its stage's default. A lane from before the split (one model and effort for all) reads as a plan on Opus
// and a build on its model (Sonnet for "default"), both by size.
import type { SessionSetting, Settings, RunStage, Source, StageSetting } from '../model.ts'
import { DEFAULT_STAGE, EFFORTS, LANES, SOURCES } from '../settings.ts'
import { asRecord, readJson, type Io } from './io.ts'
import { keyed } from './lanetable.ts'

const MODEL = /^[A-Za-z0-9._[\]-]{1,40}$/            // a /config name: no space, nothing a shell would read

function stage(got: unknown, name: RunStage): StageSetting {
  const one = asRecord(got)
  return { model: typeof one.model === 'string' && MODEL.test(one.model) ? one.model : DEFAULT_STAGE[name].model,
    effort: typeof one.effort === 'string' && EFFORTS.includes(one.effort) ? one.effort : DEFAULT_STAGE[name].effort }
}

// A lane's source: its own when it is one of SOURCES; a stored cloud (source "cloud", or cloud true from before the
// sources) reads as the subscription, as the cloud left the sources on 2026-10-30; anything else the API credit (the
// one source the runners had)
const sourceOf = (got: Record<string, unknown>): Source =>
  SOURCES.includes(got.source as Source) ? got.source as Source
    : got.source === 'cloud' || got.cloud === true ? 'subscription' : 'api'

function lane(settings: unknown, name: string): SessionSetting {
  const s = asRecord(settings)
  const got = asRecord(keyed(s, name))   // the id key, or the old name from before the move
  if (!('plan' in got) && !('build' in got) && ('model' in got || 'effort' in got)) {
    const model = got.model
    return { plan: DEFAULT_STAGE.plan, build: stage({ model: model === 'default' ? undefined : model, effort: 'by-size' }, 'build'),
      workflows: got.workflows === true, source: sourceOf(got) }
  }
  return { plan: stage(got.plan, 'plan'), build: stage(got.build, 'build'), workflows: got.workflows === true,
    source: sourceOf(got) }
}

// By size: the effort each item size takes, a Plan row and a Build row (state/sessions.json's top-level bySize, beside
// keepLogsDays: { plan: { S.. }, build: { S.. } }), each cell checked; a missing or bad one is its default. A bySize
// from before the rows (flat, sizes only) is the Plan row; the Build row then has its defaults.
export const SIZES = ['S', 'M', 'L', 'XL']
export const BY_SIZE: Record<'plan' | 'build', Record<string, string>> = {
  plan: { S: 'medium', M: 'high', L: 'xhigh', XL: 'max' },
  build: { S: 'medium', M: 'medium', L: 'high', XL: 'xhigh' },
}
const SIZE_EFFORTS = EFFORTS.filter((e) => e !== 'default' && e !== 'by-size')
const row = (got: Record<string, unknown>, defaults: Record<string, string>): Record<string, string> =>
  Object.fromEntries(SIZES.map((size) => [size, SIZE_EFFORTS.includes(got[size] as string) ? got[size] as string : defaults[size]!]))
export function bySizeFrom(json: unknown): Record<'plan' | 'build', Record<string, string>> {
  const got = asRecord(asRecord(json).bySize)
  const flat = !('plan' in got) && !('build' in got)
  return { plan: row(asRecord(flat ? got : got.plan), BY_SIZE.plan), build: row(flat ? {} : asRecord(got.build), BY_SIZE.build) }
}

// The four background jobs and the stage each borrowed before it had its own settings key
export const JOBS: Record<string, RunStage> = { groom: 'plan', docsweep: 'build', doctor: 'plan', triage: 'plan' }
const JOB_EFFORTS = EFFORTS.filter((e) => e !== 'by-size')

// A job's own settings in state/sessions.json (undefined for any missing or bad part: the caller falls back)
export function jobFrom(json: unknown, key: string): { model?: string; effort?: string; source?: Source } {
  const got = asRecord(asRecord(json)[key])
  return {
    model: typeof got.model === 'string' && MODEL.test(got.model) ? got.model : undefined,
    effort: typeof got.effort === 'string' && JOB_EFFORTS.includes(got.effort) ? got.effort : undefined,
    source: SOURCES.includes(got.source as Source) ? (got.source as Source) : undefined,
  }
}

// The four lanes of state/sessions.json as read (undefined: none, or no JSON); the runner's settings tool reads the same
export const settingsFrom = (settings: unknown): Settings =>
  Object.fromEntries(LANES.map((name) => [name, lane(settings, name)])) as Settings

export async function readSettings(io: Io, path: string): Promise<Settings> {
  return settingsFrom(await readJson(io, path))
}
