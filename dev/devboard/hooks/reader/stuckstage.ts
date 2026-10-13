// The In flight stage that is stuck (reader/hang.ts's rule), amber: "stuck 3 h 52 min (usually under 1 min) · the
// watchdog is on it" (the maintainer, 2026-10-08: "yes" to a step far past its usual time showing as stuck). A ship's
// stage from the ship that runs and the lines since it started; a build from its start line. A Claude session that
// still writes lines in its <answer>.live is not stuck, nor one that only waited for the Mac to wake. Never a request
// to the maintainer: the watchdog acts on it.
import type { Building, Ship, Stage } from '../model.ts'
import { stamp } from './clock.ts'
import { awake, hoursMinutes, lastAt, newest, shipStage, stuck, usually, usuals, waits, type Steps } from './hang.ts'
import type { Note } from './sleep.ts'

export type Stuck = { name: string; since: Date; usual: number; ran: number }   // ran: its minutes awake

// When the last build started, null when none did
function started(log: string[]) {
  for (let i = log.length - 1; i >= 0; i--) if (log[i]!.includes(' start: ')) return stamp(log[i]!)
  return null
}

// The stage stuck now: of the ship that runs, else of the build; none that waits on purpose: a Claude session while
// the sessions are held (a Pause, the network down), a push or release while the other runner holds the ship lock
// (<theirs>). <steps>: each of the lane's sessions' newest step, by its label; <asleep>: the Mac's sleep (sleep.ts)
export function stuckStage(log: string[], ship: Ship | null, build: Building | null, now: Date, held: boolean,
  theirs = false, steps: Steps = new Map(), asleep: Note[] = []): Stuck | null {
  const u = usuals(log)
  const last = lastAt(log)
  if (ship?.running_secs != null) {
    const r = shipStage(log, new Date(now.getTime() - ship.running_secs * 1000), u)
    const life = newest(last, r?.session && steps.get(r.session))
    return r && !waits(r, held, theirs) && stuck(now, r.since, life, r.usual, asleep)
      ? { name: r.stage, since: r.since, usual: r.usual, ran: awake(r.since, now, asleep) } : null
  }
  const since = build && !held ? started(log) : null
  const usual = build?.expected || u.Build
  return since && stuck(now, since, newest(last, steps.get('build')), usual, asleep)
    ? { name: 'Build', since, usual, ran: awake(since, now, asleep) } : null
}

// What the watchdog does about it: on it, gave up (left for the maintainer), or not running
const WATCHDOG = { on: 'the watchdog is on it', gaveUp: 'the watchdog gave up', off: 'the watchdog is not running' }

// That stage, amber with how long it runs awake, its usual time and the watchdog
export function markStuck(stages: Stage[], s: Stuck, watchdog: keyof typeof WATCHDOG) {
  const x = stages.find((st) => st.name === s.name && st.state !== 'done')
  if (!x) return
  Object.assign(x, { state: 'running', stuck: true, value: 'stuck', unit: hoursMinutes(s.ran),
    failed: 0, detail: `(${usually(s.usual)}) · ${WATCHDOG[watchdog]}` })
}
