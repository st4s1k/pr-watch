// The runners' lists as the reader (reader/queue.ts) gives them, typed: each item, the flaky tests, the groom
// and docs sweep, what waits for the maintainer. model.ts gives them on with the rest.

export type QueueItem = {
  n: number; title: string; size: string; kind: string; building: boolean
  parts?: { total: number; shipped: number }          // an item built in parts: how many, how many shipped (reader/parts.ts)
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

// An item waiting for the maintainer, as written (its bold words), what it asks and the rest of its entry (reader/parked.ts);
// `gone`: its text file is no longer on disk, so it was sorted and asks nothing
export type Parked = { title: string; question: string; text?: string; gone?: boolean }

// The daily docs sweep (run-queue.sh docsweep): when it looked, how many pages it queued a fix for
export type DocsSweep = { when: string; queued: number }

// `questions`: what each parked item asks, for /progress
export type Queue = { next: QueueItem[]; count: number; parked: string[]; flaky: Flaky[]; groom?: Groom | null; docs?: DocsSweep | null
  questions?: Parked[] }
