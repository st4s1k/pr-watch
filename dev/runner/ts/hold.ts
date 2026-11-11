// One step at a time (it was runner/common.sh's hold): the ship lock (the two runners and a doctor take turns to push
// and release) and the tools runner's land lock are folders; whoever made the folder holds it, its pid inside and what
// it does (<lock>/for: "the bug runner: release v1.154.3"). A holder that is gone lets go. One that waits says once in
// queue.log what for, and nothing more until it has the lock unless another took it meanwhile (the maintainer,
// 2026-10-12, on a runner that waited and said nothing: "would be nice to know why"). While stopping now none is
// taken: a step under way finishes, then the stop ends everything (board-window/src/control/stop.rs). Pure: the lock's world comes in as a
// LockWorld, the real one in lockworld.mjs. Rust has a copy for its park and release (board-window/src/ship/hold.rs): change
// both or neither.
import { stopsNow, type WaitsWorld } from './waits.ts'

export const LOOK = 5                               // seconds between two tries

// Who holds the lock and what for ("the bug runner", "release v1.154.3"), and what the one that waits does once it has
// it ("pushes the park of abc1234")
export type Step = { who: string; what: string; next: string }
export type Doing = Omit<Step, 'who'>               // the step without its holder: the world knows who it is

// Each runner by its lane ('' the feature runner): who it is in a lock (world.mjs's folders(); WHO names another)
export const RUNNERS: Record<string, string> = { '': 'the runner', bugs: 'the bug runner', testfix: 'the tests runner',
  tools: 'the tools runner', refactor: 'the Refactor runner' }

export type LockWorld = Pick<WaitsWorld, 'stopped' | 'sleep' | 'say'> & {
  make(lock: string): boolean                       // made the folder now: false when it was there
  mark(lock: string, pid: string): void             // its holder's pid, in <lock>/pid
  note(lock: string, words: string): void           // what its holder does, in <lock>/for
  holder(lock: string): string                      // that pid, '' when none
  noted(lock: string): string                       // what it does, '' when none
  alive(pid: string): boolean
  drop(lock: string): void                          // the folder gone
  since?(lock: string): string                      // when it was taken ("13:01"), '' when unknown
}

// A lock's note: "the bug runner: release v1.154.3"
export const noteOf = (s: Pick<Step, 'who' | 'what'>) => `${s.who}: ${s.what}`

// The holder's step as the one that waits says it: "the bug runner's release v1.154.3"; by its pid when it wrote no
// note (a runner started before 2026-10-12)
export function theirs(note: string, pid: string) {
  const at = note.indexOf(': ')
  return at > 0 ? `${note.slice(0, at)}'s ${note.slice(at + 2)}` : `the lock's holder (pid ${pid})`
}

// The one that waits, as its line names it: a runner's line is its own (its tag says whose); any other names itself
// ("a doctor waits for …"), so no runner's card takes its wait for the runner's (devboard reader/lockwait.ts)
const waiter = (who: string) => (Object.values(RUNNERS).includes(who) ? '' : who + ' ')

// Returns once <lock> is held for <pid> (the process that holds it: a node's own pid lets go when it dies) doing
// <step>. Its wait is said once for each holder: a new one that took the lock meanwhile is said too
export function hold(w: LockWorld, lock: string, pid: string, step: Step) {
  let told = ''                                     // the holder said last
  for (;;) {
    if (!stopsNow(w.stopped()) && w.make(lock)) {
      w.note(lock, noteOf(step))                    // before the pid: one that sees the pid finds the note too
      w.mark(lock, pid)
      if (!stopsNow(w.stopped())) return
      w.drop(lock)                                  // Stop now came this moment: let go again
    }
    const p = w.holder(lock)
    if (p && !w.alive(p)) {                         // its holder is gone
      w.drop(lock)
      continue
    }
    if (p && p !== told) {
      const since = w.since?.(lock)                 // "since 13:01" when the world knows
      w.say(`  ${waiter(step.who)}waits for ${theirs(w.noted(lock), p)}${since ? ` (since ${since})` : ''}, then ${step.next}`)
      told = p
    }
    w.sleep(LOOK)
  }
}
