// The runners' session settings as the board set them (state/sessions.json; the runner's settings tool,
// runner/ts/settingsline.ts, reads them here too as each session starts): each lane's plan and build line (model and effort), workflows and source, each part checked; what is not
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

// By size: the effort each item size takes (state/sessions.json's top-level bySize, beside keepLogsDays), each size
// checked; a missing or bad one is its default (medium for an S item, high for a larger one)
export const SIZES = ['S', 'M', 'L', 'XL']
export const BY_SIZE: Record<string, string> = { S: 'medium', M: 'high', L: 'high', XL: 'high' }
const SIZE_EFFORTS = EFFORTS.filter((e) => e !== 'default' && e !== 'by-size')
export function bySizeFrom(json: unknown): Record<string, string> {
  const got = asRecord(asRecord(json).bySize)
  return Object.fromEntries(SIZES.map((size) => [size, SIZE_EFFORTS.includes(got[size] as string) ? got[size] as string : BY_SIZE[size]!]))
}

// The four lanes of state/sessions.json as read (undefined: none, or no JSON); the runner's settings tool reads the same
export const settingsFrom = (settings: unknown): Settings =>
  Object.fromEntries(LANES.map((name) => [name, lane(settings, name)])) as Settings

export async function readSettings(io: Io, path: string): Promise<Settings> {
  return settingsFrom(await readJson(io, path))
}
