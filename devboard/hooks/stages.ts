// The stages an item goes through, a list per kind of runner: the runner's and the bug runner's Build, Check, Push,
// Release; the tools' Build, Check, Merge, Live. Each lane (lanes.ts) names its list; its reader fills them (the
// stage's state, number and words) and its In flight card (components/Lane.tsx) draws them in this order. A new stage
// is a new entry (the maintainer, 2026-10-09: "the stages can be configurable for that common in flight component").
// Pure, no $.
import type { Stage } from './model.ts'

// How a stage's number reads while it runs: the minutes so far; none (a mark only: it waits for its turn, held). The
// tools' reader counts a minutes stage and holds a none one; the runners' reader reads each stage its own way
export type StageTime = 'minutes' | 'none'

export type StageDef = {
  key: string                   // its spinner's name: build, check, push, release, merge, live
  name: string                  // as its card says it
  waits: string                 // what it waits for, before its turn
  done: string                  // what it says once done, where its reader has no better words
  time: StageTime
  weight: number                // its share of the journey bar, where its reader knows no better
}

export const BUILD_STAGES: StageDef[] = [
  { key: 'build', name: 'Build', waits: 'in the queue', done: 'ready', time: 'minutes', weight: 30 },
  { key: 'check', name: 'Check', waits: 'seconds after the build', done: 'checks passed', time: 'minutes', weight: 1 },
  { key: 'push', name: 'Push', waits: 'after the check', done: 'to main', time: 'none', weight: 1 },
  { key: 'release', name: 'Release', waits: 'after the push', done: 'released', time: 'minutes', weight: 3 },
]

export const TOOLS_STAGES: StageDef[] = [
  { key: 'build', name: 'Build', waits: '', done: 'built', time: 'minutes', weight: 6 },
  { key: 'check', name: 'Check', waits: 'tests and the type check', done: 'passed', time: 'minutes', weight: 2 },
  { key: 'merge', name: 'Merge', waits: 'into the live folder', done: 'merged', time: 'none', weight: 1 },
  { key: 'live', name: 'Live', waits: "after the runners' restart", done: 'live', time: 'none', weight: 1 },
]

// A stage before its turn: a dim mark, no number, what it waits for
export const waiting = (s: StageDef, weight = s.weight): Stage =>
  ({ name: s.name, state: 'waits', value: '–', unit: '', detail: s.waits, weight })

// The stages to draw: each entry's stage from its reader (`stages`), else it waiting; then any stage of the reader's
// the list does not name, so none is lost
export const filled = (defs: StageDef[], stages: Stage[]) => [...defs.map((s) => stages.find((x) => x.name === s.name) || waiting(s)),
  ...stages.filter((x) => !defs.some((s) => s.name === x.name))]
