// "Pause here" (the maintainer, 2026-10-13: "a pause button appearing when hovering over a row in the queue, any
// queue ... 'pause here' and a line will be drawn with a text for manual queue pauses, just like for usage"): the dev
// board's ‖ on a queue's row marks an item in that lane's own marks (state/lane-<lane>.json, kind pause-here: the item's
// title), through run-queue.sh pause-at (control.ts). It is a line in the lane's queue, not a hold of the runner (the
// maintainer, 2026-10-27: "yes, per lane"): when the runner reaches that item it waits, with the reason "reached your
// Pause here", and starts the item when the line is taken away (the × or Resume). The mark follows the item, not its
// place: a groom that moves it moves the line too. Pure: the runner's world comes in.
import { LOOK } from './waits.ts'

export type PauseAtWorld = {
  mark(): string                                    // this lane's "pause here" title, '' when none
  waiting(): string                                 // this lane's wait now, '' when none
  setWait(why: string): void                        // this lane's wait by a rule ('' ends it)
  say(line: string): void                           // a queue.log line
  sleep(seconds: number): void
}

export const REACHED = 'reached your Pause here'

// A title as an item's and as the board's say it: its spaces as one, no closing full stop
const plain = (title: string) => title.replace(/\s+/g, ' ').trim().replace(/\.$/, '')

// <item> is about to start: true while it is the one marked (the runner waits a look, said once); false when it is not,
// and a wait it had here ends
export function pauseHere(w: PauseAtWorld, item: string): boolean {
  const at = plain(w.mark())
  const why = `${REACHED} before "${item}"`
  if (at && at === plain(item)) {
    if (w.waiting() !== why) {
      w.setWait(why)
      w.say(`waits: ${why}`)
    }
    w.sleep(LOOK)
    return true
  }
  if (w.waiting().startsWith(REACHED)) w.setWait('')
  return false
}
