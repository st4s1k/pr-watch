// Which runner a runner session belongs to, for each runner's share of the week (shares.ts). A plan, build, fix or
// rebase session is its runner's: the second line of its <answer>.how, as runner/ts/session.ts writes it (a runner's session
// name, lanetable.ts). Every other session (the watchdog's doctors, the errors triage, the groom) and one with no record is
// "others". Pure.
import { splitLines } from './io.ts'
import { RUNNERS, type RunnerSession } from './lanetable.ts'

export type ShareLane = RunnerSession | 'others'

const OWN = ['plan', 'build', 'fix', 'rebase']
const LANES: string[] = RUNNERS.map((r) => r.session)

// Its label, from its answer file's name: sessions/<time>-<label>.txt
export const labelOf = (name: string) => /-([a-z]+)\.txt$/.exec(name)?.[1] ?? ''

export function laneOf(name: string, how: string): ShareLane {
  const lane = (splitLines(how)[1] ?? '').trim()
  return OWN.includes(labelOf(name)) && LANES.includes(lane) ? (lane as ShareLane) : 'others'
}
