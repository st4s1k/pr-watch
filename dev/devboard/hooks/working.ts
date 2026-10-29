// The edge of an In flight card (the runner's, the bug runner's, the tests runner's, the tools', the Rust runner's): pulsing green while that runner works,
// a Claude session of its own or a stage running (the maintainer, 2026-10-07: "I want a greeen pulsating border on
// the in flights that are actually working"); grey while it restarts; red only when it really stopped; amber while
// the bug or tests runner is off or a stage is stuck (the watchdog is on it); calm (dim) while it waits. Pure, no $.
import { calm } from './finished.ts'
import type { BoardData, Flight, Tone } from './model.ts'
import type { PauseLane } from './reader/watchlanes.ts'

export type FlightEdge = 'pulse' | 'dim' | Extract<Tone, 'inactive' | 'error' | 'warning'>

// A stage runs: not a build a pause cut off (Pause, a runner's own Pause and a network drop end the Claude sessions;
// a push, a release or a suite goes on)
const runs = (f: Flight | null | undefined, paused: boolean) =>
  !!f && f.stages.some((x) => x.state === 'running' && !(paused && x.name === 'Build'))

// A stage of it is stuck (reader/stuckstage.ts): amber, the watchdog's
const stuck = (f: Flight | null | undefined) => !!f && f.stages.some((x) => x.stuck)

const hasSession = (d: BoardData, lane: string) => (d.sessions?.runner || []).some((s) => (s.lane || '') === lane)

// That runner's Claude sessions are cut off: every runner paused (by you or the network), or that one on its own
const held = (d: BoardData, lane: PauseLane) => !!d.pause || !!d.lane_pauses?.[lane]

export function runnerEdge(d: BoardData): FlightEdge {
  const r = d.runner
  if (!r.running && !r.restarting) return calm(r.stopped) ? 'dim' : 'error'
  if (stuck(d.flight)) return 'warning'
  if (hasSession(d, '') || runs(d.flight, held(d, 'queue'))) return 'pulse'
  return r.restarting ? 'inactive' : 'dim'
}

// The bug runner's, the tests runner's and the Rust runner's, which wait for an item: the same edge
const waiterEdge = (lane: 'bugs' | 'testfix' | 'rust') => (d: BoardData): FlightEdge => {
  const b = d[lane]
  if (!b) return 'dim'
  if (b.runner.state === 'stopped') return calm(b.runner.stopped) ? 'dim' : 'error'
  if (b.runner.state === 'off' || stuck(b.flight)) return 'warning'
  if (hasSession(d, lane) || runs(b.flight, held(d, lane))) return 'pulse'
  return b.runner.state === 'restarting' ? 'inactive' : 'dim'
}
export const bugEdge = waiterEdge('bugs')
export const testEdge = waiterEdge('testfix')
export const rustEdge = waiterEdge('rust')

// The tools' item works while it is built or checked, or the tools runner has a session; Merge and Live are held
export const toolsEdge = (d: BoardData): FlightEdge => (hasSession(d, 'tools') || runs(d.tools?.flight, held(d, 'tools')) ? 'pulse' : 'dim')

// How far into its pulse a border is at a motion frame: 0 (full green) to 1 (its low green) and back, every 2 s
export const PULSE_FRAMES = 16
export const glow = (frame: number) => 1 - Math.abs((frame % PULSE_FRAMES) / (PULSE_FRAMES / 2) - 1)
