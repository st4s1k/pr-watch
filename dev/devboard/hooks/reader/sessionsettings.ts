// The runners' session settings as the board set them (state/sessions.json; runner/settings.py reads the same as each
// session starts): each lane's model, effort and workflows, each part checked; what is not right is the default.
import type { SessionSetting, Settings } from '../model.ts'
import { DEFAULT, EFFORTS, LANES } from '../settings.ts'
import { asRecord, readJson, type Io } from './io.ts'

const MODEL = /^[A-Za-z0-9._[\]-]{1,40}$/            // a /config name: no space, nothing a shell would read

function lane(settings: unknown, name: string): SessionSetting {
  const got = asRecord(asRecord(settings)[name])
  return { model: typeof got.model === 'string' && MODEL.test(got.model) ? got.model : DEFAULT.model,
    effort: typeof got.effort === 'string' && EFFORTS.includes(got.effort) ? got.effort : DEFAULT.effort, workflows: got.workflows === true }
}

export async function readSettings(io: Io, path: string): Promise<Settings> {
  const settings = await readJson(io, path)
  return Object.fromEntries(LANES.map((name) => [name, lane(settings, name)])) as Settings
}
