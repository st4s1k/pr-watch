// The plan files' names in state/plans/ (<id>-<slug>.md, app, bugs, tests, tools or refactor): the loops write them in Rust
// (board-window/src/loops/); a plan file goes when its item ships or is parked (queuedir.mjs).
import { join } from 'node:path'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { slugOf } from './names.ts'

export const PLAN_PREFIX = Object.fromEntries(RUNNERS.map((r) => [r.folder, r.id]))   // the queue's lanes: the plan files' names

// The plan file of the item titled <title> in that queue lane (state <s>)
export const planOf = (s, queueLane, title) => join(s, 'plans', `${PLAN_PREFIX[queueLane]}-${slugOf(title)}.md`)
