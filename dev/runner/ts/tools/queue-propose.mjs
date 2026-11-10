// run-queue.sh queue-propose <lane> <id>: the fold question for the item queue-add just wrote (`prw-dev run queue-add` calls it, with the
// screen shared). One short Sonnet session reads the queued items of the lane that name the same files and answers whether the new item
// folds with them (queueadd.ts propose): the fold command is printed for the maintainer's yes (queuedir fold). The add came first: with
// no answer, a Pause or no program the item stays queued alone. Exit 0 always, also for an item that is not there.
import { join } from 'node:path'
import { propose } from '../queueadd.ts'
import { proposeWorld } from '../queueaddworld.mjs'
import * as queuedir from '../queuedir.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<lane> <id>',
  help: 'the fold question for an item queue-add just wrote: a short session says whether it folds with queued items that name the same files.',
}

export async function main([lane, id]) {
  const there = [...queuedir.items(lane ?? ''), ...queuedir.itemsIn(join(queuedir.ROOT, 'later', lane ?? ''))]   // a Placed-last item is in later/
  const found = there.find((i) => i.name === id)
  if (found) await propose(proposeWorld(folders(), lane), lane, id, found.text)
  return 0
}
