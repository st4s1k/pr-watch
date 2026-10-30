// The tools runner (it was runner/tools-runner.sh; tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07:
// "I hoped it would be automated", then a third runner, "tool runner"): the tools' own queue (the item files of
// dev/queue/tools/, queuedir.mjs) built by itself, one item at a time, beside the feature and bug runners. Each pass: the clone takes main when it can
// (toolsland.ts's settleLive), STOP-tools, the usage gate, the lock on origin, the groom after an add (groom.ts: the
// files that came since the last look); then its first file by the queue rule: a fresh
// worktree of the repo at main on branch tools/<slug> (../pr-watch-work/tools),
// a plan session for an item of size M or larger, then one build session there (runner/prompt-tools.md, the lane's
// settings; plan.ts), then toolsland.ts's check, landing or park. With the lane's cloud setting on, a cloud session
// builds it instead (cloud.ts): its branch taken into the worktree, then the same check, landing or park.
// A VIP mark (vip.ts) goes first, past the usage gate (your Pause still holds it). An empty queue waits, never ends. Its queue.log lines start "[tools] ". Pure: the runner's world comes in as a
// ToolsWorld, the real one in toolsworld.mjs.
import { inCloud, cloudPrompt, parkedSays, type CloudWorld } from './cloud.ts'
import { holdWhile } from './macwait.ts'
import { freeName, short, slugOf } from './names.ts'
import { BETWEEN, gateWait, idleWait, lockGate, newCode, stopped, tries, type LoopEnd, type PassWorld } from './pass.ts'
import { planAndBuild, planNote, sizeOf, type PlanWorld } from './plan.ts'
import { land, parkItem, settleLive, type LandWorld } from './toolsland.ts'
import { nap, ready } from './waits.ts'

export const AGAIN_WAIT = 1800                      // seconds before the same item again after the network

export type ToolsWorld = LandWorld & PassWorld & Pick<PlanWorld, 'planFile'> & CloudWorld & {
  groom(added: string[]): Promise<unknown>          // the groom after an add to the tools' queue (groom.ts)
  turn(item: string): void                          // groom turn: the queue's turn moves on past the item started
  firstItem(): { name: string; title: string; text: string }   // the first file of the queue folder by the queue rule: its
                                                    // name, bold title and whole text (queuedir.ts); all '' when none
  vipItem(): { name: string; title: string; text: string } | null   // the first VIP mark's item (vip.ts), else null
  vipDone(name: string): void                       // its build ended: that item's mark is gone
  unreadLine(): string                              // the first file of the queue it cannot read as an item, ''
                                                    // when none
  newItems(): string[]                              // the titles of the files added since the last look (hand-written
                                                    // ones committed first); the groom looks at them
  oldInbox(): { name: string; title: string }[]     // the *.item files left in inbox/tools/ (the old tools inbox), by name
  takeOld(name: string): string                     // one of them through queue-add --lane tools, then to inbox/tools/done/:
                                                    // '' when queued, else the why it was refused (done/<name>.failed)
  unarchive(): string                               // queue-unarchive: the old archive sorted (cut items parked, the rest
                                                    // removed), its counts one per line; 'already sorted' when it is gone
  branchExists(branch: string): boolean
  freshTree(branch: string): boolean                // a new worktree of the repo at main on <branch>, the board's types
                                                    // copied in (Claude Code writes them where it loads the board)
  prompt(): string                                  // runner/prompt-tools.md
  planPrompt(): string                              // runner/prompt-plan.md
}

// What a build came to: built (merged or parked), again later (nothing kept), or stopping (no worktree)
export type Built = 'built' | 'again' | 'stopping'

export { slugOf }

// tools/<slug>, or tools/<slug>-2, -3 … when a parked item keeps that branch
export const freeBranch = (w: Pick<ToolsWorld, 'branchExists'>, title: string) =>
  freeName('tools', title, (b) => w.branchExists(b))

// The build session's task: runner/prompt-tools.md, then the runner's note
export const buildPrompt = (prompt: string, wt: string, branch: string, head: string, item: string, text = '') =>
  `${prompt.trimEnd()}\n\nRUNNER NOTE: your folder is ${wt}, on branch ${branch}, made from main ` +
  `at ${short(head)}. Your item: ${item}${text}`

// Where the item's words are: its file in the queue folder (read only); a pair's JSON holds its fields and names its
// words (content: a file under queue/items/). The build changes them (a part built, a new title) only by writing the whole
// new text to <part>, which the runner puts in the item after the merge. '' for an item with no file (a test's, an old one)
export const itemNote = (t: string, name: string, part = '') => !name ? '' :
  ` Your item's text: ${t}/queue/tools/${name} (read only${name.endsWith('.json') ? `; a pair: its words are in the file its content names, under ${t}/queue/items/` : ''})` +
  (part ? `; to change it (a part built, a new title) write its whole new text to ${part}.` : '.')

// The plan session's task: runner/prompt-plan.md, then the runner's note (its folder, the plan's file, the build's words
// when it found the last plan wrong)
export const planPrompt = (prompt: string, wt: string, branch: string, head: string, file: string, wrong: string,
  item: string, text = '') => `${prompt.trimEnd()}\n\nRUNNER NOTE: you plan for the tools runner: the tools are the ` +
  `pr-watch repo's dev/ folder; your folder is ${wt}, on branch ${branch}, made from main at ${short(head)} (read in ` +
  'it; edit and commit nothing). In place of WORK.md and DECISIONS.md read README.md and specs/ for ' +
  'your item; the item\'s own text is in its file in the queue folder (named below; read it, never change it). Never ' +
  'touch the live folder, its state/ or sessions/ (the plan file below is the one thing you write there). ' +
  'Write the plan to ' +
  `${file}.${wrong ? ` The build found your last plan wrong: ${wrong}. Correct the plan.` : ''} Your item: ${item}${text}`

// The old archive is sorted into Parked at a start (a no-op once it is gone)
export function sortArchive(w: ToolsWorld) {
  const sorted = w.unarchive()                      // once: the archive is gone after it (the maintainer, 2026-10-24)
  if (!/^already sorted/.test(sorted)) w.say(sorted.split('\n')[0]!)
}

// A file left in the old tools inbox (inbox/tools/: sessions still write there) goes into the queue folder, not unseen
// (the maintainer, 2026-10-24: "Runner takes them"); one queue-add refuses goes to done/ as <name>.failed
export function takeOldInbox(w: Pick<ToolsWorld, 'oldInbox' | 'takeOld' | 'say'>) {
  for (const { name, title } of w.oldInbox()) {
    const why = w.takeOld(name)
    w.say(why ? `  not taken from the old inbox: ${title || name}: ${why}` : `  taken from the old inbox: ${title || name}`)
  }
}

// A file of the queue the runner cannot read as an item, said once while it stays (never "empty" while one is there;
// 2026-10-08: six items written as bullets waited six hours). <heard>: the one said last. The idle words are said
// again when it changes. Returns the one there now.
export function unreadSaid(w: ToolsWorld, heard: string) {
  const line = w.unreadLine()
  if (line === heard) return line
  if (line) w.say(`the tools' queue has a file it cannot read as an item (its first line begins "**<title>**"): ${line}`)
  w.setIdle(false)
  return line
}

// The item built in a cloud session, its branch taken into the worktree's <branch>, then checked, landed or parked
// here: true; false when it builds here (the cloud session did not start, its branch did not come, or git could not
// take it)
export async function fromCloud(w: ToolsWorld, item: string, branch: string): Promise<boolean> {
  const got = inCloud(w, item, (cloud) => cloudPrompt(w.prompt(), w.cloudNote(), cloud, item),
    (link) => w.flight(['build', '--note', 'building in the cloud', '--link', link]))
  if (!got) return false
  if (!w.takeCloud(got.branch, got.sha)) {
    w.say(`  could not take ${got.branch} into ${branch} (see queue.log): the item builds here`)
    w.dropCloud(got.branch, got.sha)
    return false
  }
  const parked = parkedSays(w.subject(w.head(w.wt)))
  if (parked) parkItem(w, item, branch, `the cloud session says: ${parked}`)
  else {
    holdWhile(w)                                    // a ticket session waits for the Mac: no check starts
    await land(w, item, branch)
  }
  w.dropCloud(got.branch, got.sha)
  return true
}

// One item, from a fresh worktree to merged or parked
export async function buildItem(w: ToolsWorld, item: string, text = '', name = ''): Promise<Built> {
  const branch = freeBranch(w, item)
  w.dropPart(item)                                  // a new text left by a build cut short is no part of this one
  if (!w.freshTree(branch)) {
    w.say(`stopping: no worktree at ${w.wt} for ${branch} (see queue.log)`)
    return 'stopping'
  }
  w.flight(['build', '--item', item, '--branch', branch, '--by', 'runner'])
  w.say(`start: ${item}`)
  w.turn(item)
  if (w.cloudOn()) {
    if (await fromCloud(w, item, branch)) return 'built'
    w.flight(['build', '--note', 'building here'])
  }
  const end = await planAndBuild(w, {
    slug: slugOf(item), size: sizeOf(text),
    planTask: (file, wrong) => planPrompt(w.planPrompt(), w.wt, branch, w.head(w.wt), file, wrong, item, itemNote(w.t, name)),
    buildTask: (plan) => buildPrompt(w.prompt(), w.wt, branch, w.head(w.wt), item, itemNote(w.t, name, w.partPath(item))) +
      (plan ? planNote(plan, 'PARKED ') : ''),
    fresh: (first) => {                              // a retry or a second build starts in a worktree of its own
      if (first) return true
      w.dropTree(branch)
      return w.freshTree(branch)
    },
    stage: (note) => w.flight(['build', '--note', note]),   // the board's In flight says planning, then building
  })
  if (!end) {
    w.say(`stopping: no worktree at ${w.wt} for ${branch} (see queue.log)`)
    return 'stopping'
  }
  if (end.result.startsWith('READY')) {
    holdWhile(w)                                    // a ticket session waits for the Mac: no check starts
    await land(w, item, branch)
  } else if (end.result) parkItem(w, item, branch, `the build session says: ${end.result.slice(end.result.indexOf(' ') + 1)}`)
  else if (end.stopped) {                           // its STOP came while paused: nothing kept, built afresh
    w.dropTree(branch)
    w.flight(['clear'])
    return 'again'
  } else if (end.limited || end.offline || end.login || end.credit) {   // nothing kept: built afresh
    w.say(end.limited ? `  the account's usage limit: the same item ${end.limitWait.again}`
      : end.login ? '  the login failed: the same item again once it works'   // no nap: the login wait holds the start
      : '  the network or the API is down: the same item again in 30 min')
    w.dropTree(branch)
    w.flight(['clear'])
    nap(w, end.limited ? end.limitWait.seconds : end.login ? 0 : AGAIN_WAIT, w.stop)
    return 'again'
  } else parkItem(w, item, branch, 'the build session did not finish (no result line)')
  return 'built'
}

// The loop until STOP-tools, or an item that does not move
export async function toolsLoop(w: ToolsWorld): Promise<LoopEnd> {
  const built = tries()
  const lock = lockGate()
  let heard = ''
  const code = w.code()
  let sorted = false                                // the archive sorted at this start
  w.say("started: the queue folder, one item at a time")
  for (;;) {
    settleLive(w)                                   // first: stopped, this runner settles it no more
    if (w.came(w.stop)) return stopped(w, 'stopped (STOP-tools file)')
    const vip = w.vipItem()                         // a VIP mark: past the usage gate (your Pause still holds it)
    if (!w.cloudOn() && !w.agyOn() && !vip && !w.gate()) {   // a cloud or Antigravity build spends none of the week
      gateWait(w)
      continue
    }
    if (!lock.take(w)) {                            // another Mac builds: its queue changes too
      lock.wait(w)
      continue
    }
    if (!sorted) {
      sorted = true
      sortArchive(w)
    }
    takeOldInbox(w)                                 // before the groom, which then looks at what came
    await w.groom(w.newItems())                     // an item added: the groom looks at the queue
    const { name, title: item, text } = vip ?? w.firstItem()
    heard = unreadSaid(w, heard)
    if (!item) {
      if (idleWait(w, heard ? "the tools' queue holds no item it can read: waiting for one" :
        "the tools' queue is empty: waiting for an item", code)) return 'stopped'   // the restart is asked
      continue
    }
    w.setIdle(false)
    if (!vip && built.stuck(text)) {              // by its text: an item built in parts moves (pass.ts's tries)
      w.say(`no progress on "${item}" twice: stopping`)
      return 'stopping'
    }
    if (w.pauseHere(item)) {                        // its "pause here": it waits there, a look is no build try
      built.again()
      continue
    }
    if (!ready(w, w.stop, '', false)) continue      // paused, or the health check red: a STOP ends it
    const done = await buildItem(w, item, text, name)
    if (vip && done === 'built') w.vipDone(name)    // cut off ('again') or no worktree: the mark stays
    if (done === 'stopping') return 'stopping'
    if (done === 'again') built.again()
    nap(w, BETWEEN, w.stop)
    if (newCode(w, code)) return 'stopped'          // between two items
  }
}
