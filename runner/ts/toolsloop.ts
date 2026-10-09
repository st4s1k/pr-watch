// The tools runner (it was runner/tools-runner.sh; tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07:
// "I hoped it would be automated", then a third runner, "tool runner"): the tools' own queue (work.md) built by itself,
// one item at a time, beside the feature and bug runners. Each pass: STOP-tools, the usage gate, work.md put in order
// (runner/groom.py), then its first item: a fresh worktree of the tools' main on branch tools/<slug>, one build session
// there (runner/prompt-tools.md, the lane's settings), then toolsland.ts's check, merge or park. An empty queue waits,
// never ends. Its queue.log lines start "[tools] ". Pure: the runner's world comes in as a ToolsWorld, the real one in
// toolsworld.mjs.
import { short } from './names.ts'
import { BETWEEN, gateWait, idleWait, stopped, tries, type LoopEnd, type PassWorld } from './pass.ts'
import { land, parkItem, settleLive, type LandWorld } from './toolsland.ts'
import { nap, ready } from './waits.ts'

export const AGAIN_WAIT = 1800                      // seconds before the same item again after the network

export type ToolsWorld = LandWorld & PassWorld & {
  workBusy(): boolean                               // work.md edited in the live folder, or a merge under way there
  sortWork(): string[]                              // runner/groom.py sort on work.md's Queue: each move
  restoreWork(): void                               // work.md back as committed
  firstItem(): { title: string; text: string }      // the first item of work.md's Queue on the tools' main: its title
                                                    // and its whole text (tools-work.py first, text); both '' when none
  unreadLine(): string                              // the first line of that Queue it cannot read as an item, ''
                                                    // when none
  branchExists(branch: string): boolean
  freshTree(branch: string): boolean                // a new worktree of the tools' main on <branch>, the board's types
                                                    // copied in (Claude Code writes them where it loads the board)
  prompt(): string                                  // runner/prompt-tools.md
}

// What a build came to: built (merged or parked), again later (nothing kept), or stopping (no worktree)
export type Built = 'built' | 'again' | 'stopping'

// A branch name's part from an item's title: "the-runner-in-typescript-step-7-the-buil"
export const slugOf = (title: string) =>
  title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+/, '').slice(0, 40).replace(/-+$/, '')

// tools/<slug>, or tools/<slug>-2, -3 … when a parked item keeps that branch
export function freeBranch(w: Pick<ToolsWorld, 'branchExists'>, title: string) {
  const name = `tools/${slugOf(title)}`
  let branch = name
  for (let n = 2; w.branchExists(branch); n++) branch = `${name}-${n}`
  return branch
}

// The build session's task: runner/prompt-tools.md, then the runner's note
export const buildPrompt = (prompt: string, wt: string, branch: string, head: string, item: string) =>
  `${prompt.replace(/\n+$/, '')}\n\nRUNNER NOTE: your folder is ${wt}, on branch ${branch}, made from the tools' main ` +
  `at ${short(head)}. Your item: ${item}`

// work.md kept in the queue rule's order, committed in the tools' git; never over an edit in progress or a merge
export function groomTools(w: ToolsWorld) {
  if (w.workBusy()) return
  const moved = w.sortWork()
  if (!moved.length) return
  for (const m of moved) w.say(`  groomed the tools' queue: ${m}`)
  if (!w.commitWork('work.md: groomed by the runner (the queue rule)')) w.restoreWork()
}

// A line of work.md's Queue the runner cannot read as an item, said once while it stays (never "empty" while one is
// there; 2026-10-08: six items written as bullets waited six hours). <heard>: the one said last. The idle words are
// said again when it changes. Returns the one there now.
export function unreadSaid(w: ToolsWorld, heard: string) {
  const line = w.unreadLine()
  if (line === heard) return line
  if (line) w.say("the tools' queue has a line it cannot read as an item (one begins \"1. **<title>**\"): " +
    line.slice(0, 90))
  w.setIdle(false)
  return line
}

// One item, from a fresh worktree to merged or parked
export async function buildItem(w: ToolsWorld, item: string): Promise<Built> {
  const branch = freeBranch(w, item)
  if (!w.freshTree(branch)) {
    w.say(`stopping: no worktree at ${w.wt} for ${branch} (see queue.log)`)
    return 'stopping'
  }
  w.flight(['build', '--item', item, '--branch', branch, '--by', 'runner'])
  w.say(`start: ${item}`)
  const end = await w.session(buildPrompt(w.prompt(), w.wt, branch, w.head(w.wt), item), 'build')
  if (end.result.startsWith('READY')) await land(w, item, branch)
  else if (end.result) parkItem(w, item, branch, `the build session says: ${end.result.slice(end.result.indexOf(' ') + 1)}`)
  else if (end.limited || end.offline) {            // nothing kept: built afresh
    w.say(end.limited ? `  the account's usage limit: the same item ${end.limitWait.again}`
      : '  the network, the API or the login is down: the same item again in 30 min')
    w.dropTree(branch)
    w.flight(['clear'])
    nap(w, end.limited ? end.limitWait.seconds : AGAIN_WAIT, w.stop)
    return 'again'
  } else parkItem(w, item, branch, 'the build session did not finish (no result line)')
  return 'built'
}

// The loop until STOP-tools, or an item that does not move
export async function toolsLoop(w: ToolsWorld): Promise<LoopEnd> {
  const built = tries()
  let heard = ''
  w.say("started: work.md's queue, one item at a time")
  for (;;) {
    settleLive(w)                                   // first: stopped, this runner settles it no more
    if (w.came(w.stop)) return stopped(w, 'stopped (STOP-tools file)')
    if (!w.gate()) {
      gateWait(w)
      continue
    }
    groomTools(w)
    const { title: item, text } = w.firstItem()
    heard = unreadSaid(w, heard)
    if (!item) {
      idleWait(w, heard ? "the tools' queue holds no item it can read: waiting for one" :
        "the tools' queue is empty: waiting for an item")
      continue
    }
    w.setIdle(false)
    if (built.stuck(text)) {                        // by its text: an item built in parts moves (pass.ts's tries)
      w.say(`no progress on "${item}" twice: stopping`)
      return 'stopping'
    }
    if (!ready(w, w.stop, '')) continue             // paused, or the health check red: a STOP meanwhile ends it
    const done = await buildItem(w, item)
    if (done === 'stopping') return 'stopping'
    if (done === 'again') built.again()
    nap(w, BETWEEN, w.stop)
  }
}
