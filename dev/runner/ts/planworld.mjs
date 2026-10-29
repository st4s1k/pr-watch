// The PlanWorld of runner/ts/plan.ts, for real: the plan files in state/plans/ (<lane>-<slug>.md, the lane runner, bugs,
// testfix or tools), runner/prompt-plan.md, and the file a plan session wrote read back. Its folders: world.mjs's
// folders(). A plan file goes when its item ships or is parked (queuedir.mjs).
import { mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { slugOf } from './names.ts'
import { readText } from './world.mjs'

export const PLAN_PREFIX = Object.fromEntries(RUNNERS.map((r) => [r.folder, r.session]))   // the queue's lanes: the plan files' names

// The plan file of the item titled <title> in that queue lane (state <s>)
export const planOf = (s, queueLane, title) => join(s, 'plans', `${PLAN_PREFIX[queueLane]}-${slugOf(title)}.md`)

export function planWorld(f) {
  const lane = Object.keys(PLAN_PREFIX).find((l) => PLAN_PREFIX[l] === (f.lane || 'runner'))
  return {
    planFile: (slug) => {                            // a new one: an earlier plan of the item is not read as this one
      mkdirSync(join(f.s, 'plans'), { recursive: true })
      const file = planOf(f.s, lane, slug)
      rmSync(file, { force: true })
      return file
    },
    planPrompt: () => readText(join(f.t, 'runner', 'prompt-plan.md')),
    read: readText,
  }
}
