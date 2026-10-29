// The watchdog's look at the parked items: today's sort first (once), then the ones whose `Waits:` conditions are all met go back to their lane, one
// line a condition in queue.log and to pr-watch-dev (the maintainer, 2026-10-27: "by themselves, and tell me in one
// line what moved"). Pure: the queue folder comes in as a ParkWorld (queuedir.mjs parkFacts and unparkAll).
import { due, movedLines, type Back, type Facts, type Parked } from '../../devboard/hooks/reader/parkwait.ts'
import { DEV } from './flow.ts'

export type ParkWorld = {
  parkFacts(): { parked: Parked[]; facts: Facts } | null   // null: the queue folder is not there
  sortParked(): string | null   // today's parked items sorted once (parksort.ts): the line to tell, null: nothing moved
  unparkAll(back: Back[]): { lane: string; id: string; why: string }[]   // the ones that moved; a refused one stays parked
  say(line: string): void
  tell(name: string, text: string): unknown
}

export function parkLook(w: ParkWorld): void {
  const sorted = w.sortParked()
  if (sorted) {
    w.say(`watchdog: ${sorted}`)
    w.tell(DEV, sorted)
  }
  const got = w.parkFacts()
  if (!got) return
  const { back } = due(got.parked, got.facts)
  if (back.length === 0) return
  for (const line of movedLines(w.unparkAll(back))) {
    w.say(`watchdog: ${line}`)
    w.tell(DEV, line)
  }
}
