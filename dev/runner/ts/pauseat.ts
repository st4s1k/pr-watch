// "Pause here" (the maintainer, 2026-10-13: "a pause button appearing when hovering over a row in the queue, any
// queue ... 'pause here' and a line will be drawn with a text for manual queue pauses, just like for usage"): the dev
// board's ‖ on a queue's row writes state/PAUSE-AT-<lane> (queue, bugs, tools) with that item's title, through
// run-queue.sh pause-at (control.ts). Just before that item would start, the mark becomes that runner's own Pause
// (state/PAUSED-<lane>), so its session starts at Resume, and the mark goes. The mark follows the item, not its place:
// a groom that moves it moves the pause too. Pure: the runner's world comes in.
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'
import { pauseFile } from '../../devboard/hooks/reader/watchlanes.ts'

export const pauseAtFile = (lane: string) => `PAUSE-AT-${lane}`   // in state/: the title that runner pauses before

export type PauseAtWorld = {
  read(name: string): string                        // state/<name>, '' when none
  write(name: string, text: string): void
  remove(name: string): void
  say(line: string): void                           // a queue.log line
  now(): Date
}

// A title as an item's and as the board's say it: its spaces as one, no closing full stop
const plain = (title: string) => title.replace(/\s+/g, ' ').trim().replace(/\.$/, '')

// <item> is about to start in <lane>'s runner: true when it is the one marked, that runner paused before it
export function pauseHere(w: PauseAtWorld, lane: string, item: string): boolean {
  const at = plain(w.read(pauseAtFile(lane)))
  if (!at || at !== plain(item)) return false
  w.write(pauseFile(lane, w.read(LANE_IDS) !== ''), isoSeconds(w.now()) + '\n')
  w.remove(pauseAtFile(lane))
  w.say(`paused before "${item}": your pause here; Resume goes on with it`)
  return true
}
