// The PlanWorld of runner/ts/plan.ts, for real: the plan files in state/plans/ (<lane>-<slug>.md, the lane runner, bugs
// or tools), runner/prompt-plan.md, and the file a plan session wrote read back. Its folders: world.mjs's folders().
import { mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { readText } from './world.mjs'

export function planWorld(f) {
  return {
    planFile: (slug) => {                            // a new one: an earlier plan of the item is not read as this one
      mkdirSync(join(f.s, 'plans'), { recursive: true })
      const file = join(f.s, 'plans', `${f.lane || 'runner'}-${slug}.md`)
      rmSync(file, { force: true })
      return file
    },
    planPrompt: () => readText(join(f.t, 'runner', 'prompt-plan.md')),
    read: readText,
  }
}
