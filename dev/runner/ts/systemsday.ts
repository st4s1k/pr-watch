// The three systems' daily run (the maintainer, 2026-10-29: "yes to all five and the split"; DECISIONS "PR Watch's
// backend is rebuilt in Rust beside the old app", (1)): a Refactor item ships when cargo passes on this Mac (cargo.ts), and
// Windows and Linux run once a day on main's head. When that head changed a file under crates/ since the last daily run,
// systemsCheck (systems.ts) runs on it. A system that fails is one queue.log line, which the dev board turns into a
// notification (board-window/src/reader/systems.rs), and with QUEUE_FIX_ITEMS on also one fix item in the Bugs lane,
// titled with the system and the sha. A system that does not answer is a line and nothing more: a machine that is off is
// no code to mend. The head is kept after the run, so a second run on the same sha asks nothing and queues nothing, and a
// run that died is run again by the next day's. The watchdog starts it once a day in a session of its own (watchdog.ts):
// the copy's run takes up to an hour when a machine is off, and no runner waits for it. Pure: the runner's world comes in
// as a DayWorld, the real one in systemsdayworld.mjs.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import type { Item } from './bugitems.ts'
import { short } from './names.ts'
import { systemsCheck, type SystemsWorld } from './systems.ts'

export const QUEUE_FIX_ITEMS = false                // the maintainer, 2026-10-29: "I wanna see as much progress as possible on mac first"

export type DayWorld = SystemsWorld & {
  head(): string                                    // origin/main, fetched first; '' when it could not be read
  seen(): string                                    // state/.systems-day: the head the last daily run looked at; '' when none
  see(sha: string): void
  now(): Date
  add(item: Item, lane: 'bugs'): { ok: boolean; said: string }   // queue-add --force, in the Bugs lane
}

// The fix item of <system>, which fails on <sha> (<log>: the failed run's log), found at <at> ("2026-10-30 04:12"):
// S · bug, titled with the system and the sha
export function fixItem(system: string, sha: string, log: string, at: string): Item {
  const title = `${system} fails on ${short(sha)}.`
  const file = log.slice(log.lastIndexOf('/') + 1)  // in the clone's dev/sessions/, where a session in the clone finds it
  const text = `**${title}** *(S · bug)* Found by the daily run of the three systems on main's head ${short(sha)} (${at}): ` +
    `cargo fmt, clippy or test fails on ${system}. The failed job's log is dev/sessions/${file}: read it and find the cause. ` +
    'Fix the code for that system, and keep what differs per system behind the core adapter (dev/specs/rust-migration.md, ' +
    `rule 4). Add a test that fails without the fix, where this Mac can run it. The next daily run checks ${system} again.`
  return { name: `systems-${system}-${short(sha)}`, title, text: text + '\n' }
}

// One daily run: nothing when main did not move since the last one, or changed nothing under crates/
export function systemsDay(w: DayWorld, fixItems = QUEUE_FIX_ITEMS): void {
  const head = w.head()
  if (!head || head === w.seen()) return            // main did not move since the last daily run: nothing to ask
  const found = systemsCheck(w, head)               // says each system in queue.log; nothing under crates/ changed: no run, no word
  if (fixItems) {
    for (const system of found.bad) {
      const took = w.add(fixItem(system, head, found.log, ymdhm(w.now())), 'bugs')
      w.say(`  ${system}: ${took.said}`)
    }
  }
  w.see(head)                                       // after the run: one that died is run again by the next day's
}
