// The runners' session settings as the board set them (state/sessions.json; the runner's settings tool,
// runner/ts/settingsline.ts, reads them here too as each session starts): each lane's plan and build line (model and effort), workflows and cloud, each part checked; what is not
// right is its stage's default. A lane from before the split (one model and effort for all) reads as a plan on Opus
// and a build on its model (Sonnet for "default"), both by size.
import type { SessionSetting, Settings, RunStage, StageSetting } from '../model.ts'
import { DEFAULT_STAGE, EFFORTS, LANES } from '../settings.ts'
import { asRecord, readJson, type Io } from './io.ts'

const MODEL = /^[A-Za-z0-9._[\]-]{1,40}$/            // a /config name: no space, nothing a shell would read

function stage(got: unknown, name: RunStage): StageSetting {
  const one = asRecord(got)
  return { model: typeof one.model === 'string' && MODEL.test(one.model) ? one.model : DEFAULT_STAGE[name].model,
    effort: typeof one.effort === 'string' && EFFORTS.includes(one.effort) ? one.effort : DEFAULT_STAGE[name].effort }
}

// The tests runner's load limit as the runner reads it: a whole number from 1 to 200; none else is kept
const loadOf = (got: Record<string, unknown>) =>
  typeof got.load === 'number' && Number.isInteger(got.load) && got.load >= 1 && got.load <= 200 ? { load: got.load } : {}

function lane(settings: unknown, name: string): SessionSetting {
  const got = asRecord(asRecord(settings)[name])
  if (!('plan' in got) && !('build' in got) && ('model' in got || 'effort' in got)) {
    const model = got.model
    return { plan: DEFAULT_STAGE.plan, build: stage({ model: model === 'default' ? undefined : model, effort: 'by-size' }, 'build'),
      workflows: got.workflows === true, cloud: got.cloud === true }
  }
  return { plan: stage(got.plan, 'plan'), build: stage(got.build, 'build'), workflows: got.workflows === true,
    cloud: got.cloud === true, ...(name === 'testfix' ? loadOf(got) : {}) }
}

// The four lanes of state/sessions.json as read (undefined: none, or no JSON); the runner's settings tool reads the same
export const settingsFrom = (settings: unknown): Settings =>
  Object.fromEntries(LANES.map((name) => [name, lane(settings, name)])) as Settings

// The tests runner's load limit: its "load" when a whole number from 1 to 200, else 20
export const loadLimit = (settings: unknown) => settingsFrom(settings).testfix.load ?? 20

export async function readSettings(io: Io, path: string): Promise<Settings> {
  return settingsFrom(await readJson(io, path))
}
