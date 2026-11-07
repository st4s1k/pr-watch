// The watchdog's look at the queue groom (the maintainer, 2026-11-06 10:27: "I need a scheduled or conditional grooming sweep of
// all queue items, in all quques, for consistency and relevance, it should be in rust in the devboard app"): each look it asks
// the Rust code check (prw-dev run groom-check tick), which looks at most hourly and when the queue changed, moves freed
// items back, starts a down runner whose lane holds an item, and writes its flags as asks; any move or start is told to
// pr-watch-dev once; when it says a model sweep is due, `run-queue.sh groom sweep` starts in a tmux session of its own, as the
// systems' daily run does: no runner waits for it. Pure: the world comes in.
import type { ControlWorld } from './control.ts'
import { DEV } from './flow.ts'
import type { FlowWorld } from './flowlook.ts'

export const SWEEP = 'pr-watch-groom-sweep'         // the tmux session of a sweep

export type GroomLookWorld = Pick<ControlWorld, 't' | 'has' | 'start' | 'say'> & Pick<FlowWorld, 'tell'> & {
  groomTick(): string                               // what `groom-check tick` printed ('' when it did not look or the program is not built)
  held(): boolean                                   // no Claude session starts: a Pause, the health check red
}

export function groomLook(w: GroomLookWorld): void {
  const said = w.groomTick()
  const moves = said.split('\n').filter((l) => /^groom (moved|started|could not): /.test(l))
  if (moves.length > 0) {
    const told = w.tell(DEV, moves.join('\n'))
    if (told.status !== 'sent') w.say(`watchdog: groom: ${DEV} not reached (${told.why})`)
  }
  const due = /^sweep due: (daily|weekly|refill)$/m.exec(said)
  if (!due || w.has(SWEEP) || w.held()) return
  w.start(SWEEP, `${w.t}/run-queue.sh groom sweep`)
  w.say(`watchdog: groom: a ${due[1]} sweep is due, started`)
}
