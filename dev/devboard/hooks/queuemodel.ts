// The runners' lists as the reader (reader/queue.ts) gives them, typed: each item, the flaky tests, the groom
// and what waits for the maintainer. model.ts gives them on with the rest.

export type QueueItem = {
  n: number; title: string; size: string; kind: string; building: boolean
  id?: string                                         // the item's id (its file), for the devboard's "after <id>" (reader/queuefolder.ts)
  parts?: { total: number; shipped: number }          // an item built in parts: how many, how many shipped (reader/parts.ts)
  after?: string[]                                    // the ids of its unmet needs (reader/queuefolder.ts)
  cost?: number                                       // what it is expected to cost, M units (reader/expected.ts)
  spent?: number                                      // the item being built: what its build spent so far, M units
  minutes?: number                                    // how long its build is expected to take, each part (the devboard's reader/queue.rs; node no longer makes it)
  ran?: number                                        // the item being built: how long its build ran so far, minutes
}

export type Queue = { next: QueueItem[]; count: number }
