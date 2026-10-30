// The runners' lists as the reader (reader/queue.ts) gives them, typed: each item, the flaky tests, the groom
// and docs sweep, what waits for the maintainer. model.ts gives them on with the rest.

export type QueueItem = {
  n: number; title: string; size: string; kind: string; building: boolean
  id?: string                                         // the item's id (its file), for the devboard's "after <id>" (reader/queuefolder.ts)
  vip?: true                                          // marked VIP: it builds first, past the automatic waits (reader/vip.ts)
  parts?: { total: number; shipped: number }          // an item built in parts: how many, how many shipped (reader/parts.ts)
  waits?: string                                      // an unmet need: "waits for <title>" (reader/needwait.ts)
  after?: string[]                                    // the ids of its unmet needs (reader/queuefolder.ts)
  md?: string                                         // its text as Markdown, for the devboard (reader/queuefolder.ts)
  spec?: string                                       // the spec its text names, its full path (reader/spec.ts)
  cost?: number                                       // what it is expected to cost, M units (reader/expected.ts)
  window_pct?: number                                 // the same in ≈ % of the 5-hour window
  spent?: number                                      // the item being built: what its build spent so far, M units
  minutes?: number                                    // how long its build is expected to take, each part (reader/buildtime.ts)
  ran?: number                                        // the item being built: how long its build ran so far, minutes
}
export type Flaky = { time: string; commit: string; test: string }

// The groom (run-queue.sh groom): when it looked, how many items it dropped, what it asks you about
export type Groom = { when: string; dropped: number; asks: { list: string; title: string; why: string }[] }

// The daily docs sweep (run-queue.sh docsweep): when it looked, how many pages it queued a fix for
export type DocsSweep = { when: string; queued: number }

export type Queue = { next: QueueItem[]; count: number; flaky: Flaky[]; groom?: Groom | null; docs?: DocsSweep | null }
