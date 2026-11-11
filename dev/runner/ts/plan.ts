// A plan session before the build, and one more build after a failed one (the maintainer, 2026-10-15: "those lower
// models can be good with a good plan, and faster and cheaper"; specs/plan-build-split.md): for an item of size M or
// larger a plan session (Opus, runner/prompt-plan.md) writes the plan to a file, the build session (Sonnet) follows it
// and its text goes into the build's prompt. A build that finds the plan wrong ends with "plan wrong: <why>": one more
// plan with those words, then one more build. A build or fix that fails gets one more session on Opus, high, in a
// clean folder; none when it ran on Opus already. An S item has no plan session: its queue text names its files and
// tests. The build loop (buildloop.ts) runs an item through planAndBuild; the tools loop has its Rust twin
// (board-window/src/loops/plan.rs: change both or neither). Pure: the lane's own parts come
// in as a Run.
import { inboxItem } from '../../devboard/hooks/reader/items.ts'
import type { SessionEnd, SessionOpts } from './session.ts'
export type PlanWorld = {
  say(line: string): void
  read(path: string): string                        // '' when none
  planFile(slug: string): string                    // a new plan file, state/plans/<lane>-<slug>.md (its folder made)
  session(task: string, label: string, opts?: SessionOpts): Promise<SessionEnd>
}

// The lane's own parts of one item
export type Run = {
  slug: string                                      // the item's name in a file name
  noPlan?: boolean                                  // the Refactor lane: it builds straight from the spec (2026-10-30)
  size: string                                      // S, M, L or XL; '' when its text has none
  planTask(file: string, wrong: string): string     // the plan session's task; <wrong>: the build's words, '' at first
  buildTask(plan: string): string                   // the build session's task, with the plan ('' for none)
  fresh(first: boolean): boolean                    // the build folder clean for the next session; false: it cannot be
  stage(note: string): void                         // what the item is doing now, planning or building
}

// The build's words for a plan it cannot follow, in the PLAN NOTE (<end>: how its lane ends a session that failed)
export const planNote = (plan: string, end: string) => '\n\nPLAN NOTE (the maintainer, 2026-10-15: "those lower models ' +
  'can be good with a good plan"): a plan session wrote this plan for your item. Build exactly this plan, test first, ' +
  'and read only what it names. A step that cannot work as written (a file or function that is not there, a test that ' +
  `cannot fail first, a change that breaks another test): end ${end}plan wrong: <why, in one line>. The plan:\n\n${plan}`

// An item's size from its text, "**Title** *(L · behaviour)* …" (a file of the queue folder) or numbered, "1. **Title**
// …" (the title may run onto more lines): '' when it has none
export const sizeOf = (text: string) => inboxItem(text.replace(/^\d+\. /, ''))?.size ?? ''

const PLAN_WRONG = /plan wrong:(.*)$/i                // its spaces go with the trim
export const wrongPlan = (result: string) => PLAN_WRONG.exec(result)?.[1]?.trim() || ''

// Whether the item gets a plan session: not an S item
export const planned = (size: string) => size !== 'S'

// A build's end that says it cannot check the item here (the engine it needs is not on the runner): its why, '' when not
const CANNOT_CHECK = /cannot check here:(.*)$/i
export const cannotCheck = (result: string) => CANNOT_CHECK.exec(result)?.[1]?.trim() || ''

const nameOf = (answer: string) => answer.slice(answer.lastIndexOf('/') + 1)
// A build that ends "already fixed/built at base": the item is in the base it builds on (it is being shipped): no failure
const ALREADY = /already (?:fixed|built|done) at base/i
export const alreadyBuilt = (result: string) => ALREADY.test(result)
const failed = (end: SessionEnd) => !end.stopped && !end.limited && !end.offline && !end.login && !end.credit && !/^(READY|WAITING) /.test(end.result) &&
  !cannotCheck(end.result) && !alreadyBuilt(end.result)    // no Opus retry: it would repeat the same checks (2026-10-23)

// The item from its plan to its build, the end that its lane takes: the build's, or the plan's when that ended on the
// usage limit, the network, the login or the API credit (the lane waits and builds again, as for a build); null when the folder cannot be made
// clean. A plan session that asks the maintainer something has made no plan: the build goes on and asks it itself, as
// its own steps say (only a build writes the question where the maintainer reads it)
export async function planAndBuild(w: PlanWorld, run: Run): Promise<SessionEnd | null> {
  const plans: string[] = []                        // answer files of this item's earlier sessions: their cost is its
  const before: string[] = []
  let wrong = ''
  for (let round = 0; ; round++) {
    if (!run.fresh(round === 0)) return null
    let plan = ''
    if (planned(run.size) && !run.noPlan) {
      run.stage('planning')
      const file = w.planFile(run.slug)
      const made = await w.session(run.planTask(file, wrong), 'plan', { size: run.size })
      plans.push(nameOf(made.answer))
      if (made.stopped || made.limited || made.offline || made.login || made.credit) return made
      plan = made.result.startsWith('READY') ? w.read(file).trim() : ''
      if (!plan) w.say('  no plan came: the build goes on without one')
    }
    run.stage('building')
    let end = await w.session(run.buildTask(plan), 'build', { size: run.size, plans, before })
    const why = wrongPlan(end.result)
    if (why && plan && round === 0) {               // a plan that cannot be built: a better one, once
      w.say(`  the build found the plan wrong (${why}): one more plan`)
      before.push(nameOf(end.answer))
      wrong = why
      continue
    }
    if (failed(end) && !/opus/i.test(end.model)) {
      w.say('  the build did not finish: one more, on Opus, high')
      before.push(nameOf(end.answer))
      if (!run.fresh(false)) return null
      run.stage('building again')
      end = await w.session(run.buildTask(why ? '' : plan), 'build', { size: run.size, retry: true, plans, before })
    }
    return end
  }
}
