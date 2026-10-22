// Which runner a runner session belongs to, for each runner's share of the week (shares.ts). A plan, build, fix or
// rebase session is its runner's: the second line of its <answer>.how, as runner/ts/session.ts writes it (runner, bugs,
// testfix or tools). Every other session (the watchdog's doctors, the errors triage, the groom) and one with no record is
// "others". Pure.
import { splitLines } from './io.ts'

export type ShareLane = 'runner' | 'bugs' | 'testfix' | 'tools' | 'others'

const OWN = ['plan', 'build', 'fix', 'rebase']
const LANES = ['runner', 'bugs', 'testfix', 'tools']

// Its label, from its answer file's name: sessions/<time>-<label>.txt
export const labelOf = (name: string) => /-([a-z]+)\.txt$/.exec(name)?.[1] ?? ''

export function laneOf(name: string, how: string): ShareLane {
  const lane = (splitLines(how)[1] ?? '').trim()
  return OWN.includes(labelOf(name)) && LANES.includes(lane) ? (lane as ShareLane) : 'others'
}
