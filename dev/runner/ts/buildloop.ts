// The feature, bug and tests runners' loop (it was run-queue.sh's loop): one queue item at a time, item N+1 built on item N
// while N ships beside it (one build and one ship at a time). Each pass: STOP, the usage gate, the lock on origin
// (control/originlock.rs: one Mac builds), the inbox on the base (inbox.ts), the groom
// after an add (board-window/src/cmds/groomrun.rs), the first item of the runner's list, the waits (waits.ts), one build session in
// ../pr-watch; READY ships it beside the next build (Rust's ship, board-window/src/ship/ship.rs, in a process of its own).
// It ends when the queue is empty, at STOP, when an item does not move twice (inbox.ts's stateOf the same), or
// after two parked items in a row; the bug runner and the tests runner wait for an item instead of ending. A session
// stopped by the account's usage limit or the network is built again later on the same base, never parked. The queue
// is the folder dev/queue/<lane>/, so a pass puts nothing on main before its build. Before each build, what its build
// folder has uncommitted goes on a branch (keep.ts), so a build never meets an earlier one's leftovers. An item of size
// M or larger has a plan session first and its build follows the plan, a failed build gets one more on Opus (plan.ts).
// The feature runner
// starts nothing and pushes nothing while the Bugs queue has an item (bugswait.ts); a ship that found one is held:
// its item stays in the queue and is built again once Bugs are empty. Pure: the runner's world comes
// in as a BuildWorld, the real one in buildworld.mjs.
import { inboxItem, sameTitle } from '../../devboard/hooks/reader/items.ts'
import { bugsLook, type BugsWorld } from './bugswait.ts'
import { CARGO_NOTE, REFACTOR_NOTE } from './cargo.ts'
import { applyInbox, stateOf, type InboxWorld, type Queued, type SaveWorld } from './inbox.ts'
import { keep, LEFT_BEFORE, type KeepWorld } from './keep.ts'
import { nameOf, short, shown, slugOf } from './names.ts'
import { BETWEEN, gateWait, IDLE_WAIT, idleWait, lockGate, napStop, stopped, tries, vipPastGate, type LoopEnd, type PassWorld } from './pass.ts'
import { alreadyBuilt, cannotCheck, planAndBuild, planNote, type PlanWorld } from './plan.ts'
import { batchNote, pickBatch, planBatchNote, recheck, retried, TESTS_NOTE, TESTS_PLAN_NOTE, TESTS_RUNNER_NOTE,
  type BatchItem, type RecheckWorld } from './testbatch.ts'
import { TESTS_HEAD } from './testrules.ts'
import type { VipMark } from './vip.ts'
import { nap, ready } from './waits.ts'

export const NET_WAIT = 300                         // before the same item again after the network dropped, doubled
export const LONGEST_NET_WAIT = 3600                // each time up to an hour
export const MOST_PARKS = 2                         // items parked in a row before the runner stops

export type BuildWorld = InboxWorld & Pick<SaveWorld, 'fetch' | 'mainHead'> & PassWorld &
  Pick<PlanWorld, 'read' | 'planFile' | 'session'> &
  RecheckWorld & BugsWorld & {
  agyOn(): boolean                                  // the lane runs on Antigravity (settings <lane> --source): the usage
                                                    // gate is not asked, its builds spend none of the Claude week
  lane: string                                      // '' the feature runner, bugs the bug runner, testfix the tests runner
  dev: string                                       // its build folder: ../pr-watch-work/dev (/bugs, /testfix)
  list: string                                      // its list: Queue (Bugs; the tests runner's own file's Queue)
  onMain(sha: string): boolean                      // the commit is already on origin/main (its item shipped)
  devTree(): void                                   // the build folder there (a worktree of ../pr-watch)
  groom(list: string, added: string[]): Promise<unknown>   // the groom after an add (cmds/groomrun.rs)
  turn(item: string): void                          // groom turn: the list's turn moves on past the item started
  subject(sha: string): string
  subjects(from: string, to: string): string[]      // the commit subjects after <from> up to <to>, oldest first
  workAt(sha: string): Queued[]                     // the queue folder's items in order, as of that commit
  pull(): void                                      // ../pr-watch pulled, a fast-forward only
  prompt(): string                                  // runner/prompt.md
  planPrompt(): string                              // runner/prompt-plan.md
  testRules(base: string): string                   // WORK.md's Tests section at <base> (testrules.ts)
  ship(sha: string, title: string, past?: boolean): Promise<string>   // shipped beside the next build: shipped, parked,
                                                    // unpushed or else; <title>: its item's as the build started ('': by
                                                    // its subject); <past>: a VIP item, not held for Bugs
  lastShipped(): string                             // the lane's shipped mark (state/lane-<lane>.json): the sha this runner put on main
  replay(dir: string, sha: string, onto: string, from: string): Promise<string>   // rebase.ts's: the new sha or ''
  park(sha: string, why: string, title: string): boolean   // park.ts's: to dev/queue/parked/<lane>/, the queue
                                                    // goes on; the item found by <title>, as the build started
  retryAlone(title: string, why: string): boolean   // park.ts's: the item back at the top marked Retry alone
  partPath(item: string): string                    // where a build writes its item's whole new text (a part built)
  setAside(base: string): void                      // what the build left stashed, the build folder back at <base>
  keepWork: KeepWorld['keepWork']                   // keep.ts's: what the build folder has uncommitted, on a branch
  itemSpec?(item: string): string
  parts?(item: string): number                      // the item's part files (a fold: 2 or more)
  claim?(item: string): boolean                     // the Refactor lane's two builders: false when the other builds or ships
                                                    // the item; true takes it (the next workAt leaves a refused one out)
  // VIP (vip.ts): the lane's first mark while its item is in the queue and not being shipped; one item's mark gone when its build ends with no READY (a shipped item's goes in queuedir done)
  vipItem?(): VipMark | null
  vipDone?(item: string): void
  sweep?(verb: 'stamp' | 'used', folder: string): void   // target-sweep's: stamp before a build, used after it deletes what it did not use
}

const BUG_NOTE = ' You are the BUG runner: your build folder is ../pr-watch-work/bugs wherever the steps say ' +
  '../pr-watch-work/dev (never touch ../pr-watch-work/dev: the feature runner builds there), and your item is the first of ' +
  'the Bugs queue (dev/queue/bugs/), not the app queue (dev/queue/app/).'

// The lane's note in the build prompt, after the base: what is different for that runner (the feature runner's is the cargo words alone;
// a lane that builds Rust has them: the feature, bug and Refactor runners, 2026-11-08)
const LANE_NOTE: Record<string, string> = { '': CARGO_NOTE, bugs: BUG_NOTE + CARGO_NOTE, testfix: TESTS_RUNNER_NOTE }

// The Refactor note names the folders of the builder that reads it: refactor and refactor-fix, or refactor-2 and refactor-2-fix
const refactorNote = (dev: string) => {
  const own = dev.replace(/\/$/, '').split('/').pop()
  return REFACTOR_NOTE.replace('pr-watch-work/refactor-fix', `pr-watch-work/${own}-fix`).replace(/pr-watch-work\/refactor(?!-)/, `pr-watch-work/${own}`)
}

// What an empty queue says for the runners that wait for items ('' the feature runner)
const IDLE: Record<string, string> = { '': 'no features queued', bugs: 'no bugs queued', testfix: 'no tests queued', refactor: 'no Refactor items queued' }

// The lane's words on tests: the tests runner's own, else WORK.md's Tests section, pasted word for word
const testNote = (lane: string, tests: string) => {
  if (lane === 'testfix') return TESTS_NOTE
  return tests ? TESTS_HEAD + tests : ''
}

// Where a build writes its item's new text: its file in the lane's queue folder is read only (a part built)
const PART_NOTE = (part: string) => ' Its file in dev/queue/<lane>/ is read only. A part built: write the ' +
  'item\'s whole new text (title, tag, body, its "Built in <N> parts" and each "Part N built <date>: <what>" line, ' +
  `Pinned and Queued lines) to ${part}; the runner puts it in the item's file when your commit ships, and the item ` +
  'stays queued. The last part writes no file: the item leaves the queue when it ships.'

// A fold's note: its parts are built in order as one commit, each one said by part-built (board-window/src/cmds/partbuilt.rs)
export const foldNote = (parts: number) => parts < 2 ? '' :
  `\n\nYour item is a fold of ${parts} parts, its part files in the order its JSON lists them. Build them in that order, ` +
  'still as ONE commit. As you finish each part, run `{TOOLS}/run-queue.sh part-built <N> ' +
  '<what it did, a few words>`.'

// The build session's task, word for word as the bash said it: runner/prompt.md, then the runner's note
export const buildPrompt = (prompt: string, base: string, dev: string, lane: string, tests: string,
  item: string, part = '') => `${prompt.trimEnd()}\n\nRUNNER NOTE, overrides step 1's base: build on commit ${base}, ` +
  `not origin/main: \`git -C ${shown(dev)} checkout -B <branch> ${base}\`.${lane === 'refactor' ? refactorNote(dev) : LANE_NOTE[lane] ?? ''} It holds the ` +
  'items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. ' +
  'Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder\'s may be one item behind).' +
  `${testNote(lane, tests)}\n\nYour item: ${item}${part ? PART_NOTE(part) : ''}`

const PLAN_NOTE: Record<string, string> = {
  bugs: 'You are the BUG runner: your folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev, ' +
    'and your item is the first of the Bugs queue (dev/queue/bugs/). ',
  testfix: TESTS_PLAN_NOTE,
}

// The plan session's task: runner/prompt-plan.md, then the runner's note (the base to read the code at, the plan's file,
// the build's words when it found the last plan wrong)
export const planPrompt = (prompt: string, base: string, dev: string, lane: string, file: string, wrong: string,
  item: string) => `${prompt.trimEnd()}\n\nRUNNER NOTE: read the code at commit ${base}, not origin/main: ` +
  `\`git -C ${shown(dev)} checkout --detach ${base}\` (a checkout to read in; edit and commit nothing there). ` +
  `${PLAN_NOTE[lane] ?? ''}Read WORK.md and DECISIONS.md from ` +
  `${shown(dev)} after the checkout. Write the plan to ${file}.` +
  `${wrong ? ` The build found your last plan wrong: ${wrong}. Correct the plan.` : ''}\n\nYour item: ${item}`

// The loop until it ends; <first>: a built commit to ship first while the next item builds on it ('': none)
export async function buildLoop(w: BuildWorld, first: string): Promise<LoopEnd> {
  const built = tries()
  const lock = lockGate()
  const code = w.code()                             // an idle runner starts again when this changes (pass.ts)
  let netWait = NET_WAIT
  let base = ''                                     // the item being shipped: the next one builds on it
  let start = ''                                    // a base not built on yet: the next pass starts on it
  let parks = 0
  let shipping: Promise<string> | null = null
  const bugsLooked = bugsLook()
  let held = false                                  // the item shipped last was held for Bugs (its branch is kept)
  const parked = () => {                            // false when two in a row: something larger is wrong
    parks++
    if (parks < MOST_PARKS) return true
    w.say('stopping: two items parked in a row')
    return false
  }
  const finish = async (onIt = false) => {         // the item being shipped, waited for; false: the runner stops
    if (!shipping) return true
    const shipped = await shipping
    shipping = null
    if (shipped === 'shipped') parks = 0
    else if (shipped === 'held') {                  // not pushed, not parked: no count; built again when Bugs are empty
      held = true
      built.again()
      base = ''
      start = ''                                    // a base with the held item in it is no base
    }
    else if (shipped === 'parked') {                // its commit is not on main: no base for an item not built yet
      if (!onIt) { base = ''; start = '' }
      return parked()
    }
    else if (shipped === 'retried') {}              // back at the top to be built alone: no count toward MOST_PARKS
    else {                                          // the push named when it was the push (2026-10-14)
      w.say(`stopping: ${shipped === 'unpushed' ? 'the push could not land' : 'the item being tested failed'}`)
      return false
    }
    return true
  }
  const parkIt = (sha: string, why: string, item: string, cannot: string) => {   // false: the runner stops
    if (!w.park(sha, why, item)) {
      w.say(cannot)
      return false
    }
    if (!parked()) return false
    base = ''
    return true
  }
  const retryUnbuilt = async (batch: BatchItem[], from: string, to: string) => {   // a batch item its build made no
    const made = w.subjects(from, to)               // commit for goes back to the top, built alone next; no count
    const none = batch.filter((i) => !made.some((m) => sameTitle(m, i.title)))   // toward MOST_PARKS
    if (none.length && !(await finish())) return false
    for (const i of none) w.retryAlone(i.title, 'its batch build made no commit for it')
    return true
  }
  const shipReady = async (built: string, item: string, vipItem = '') => {   // a built commit, shipped beside the next build
    let sha = built                                 // (false: the runner stops)
    if (!(await finish(true))) return false
    if (held) {                                     // the item before it waits for Bugs: this one, built on it, waits too
      held = false
      w.say(`  ${short(sha)} kept, not shipped: the item before it waits for the Bugs queue`)
      return true
    }
    const shipped = w.lastShipped()
    if (base && shipped !== base) {                 // the item before got a fix, or was replayed over a release
      const moved = await w.replay(w.dev, sha, shipped, base)
      if (!moved) {
        return parkIt(sha, 'it does not rebase onto main after the item before it was fixed or parked', item,
          `stopping: ${short(sha)} does not rebase onto the fixed item before`)
      }
      sha = moved
    }
    shipping = w.ship(sha, item, !!vipItem)
    base = sha
    netWait = NET_WAIT
    return true
  }
  w.devTree()
  if (first) {
    w.say(`shipping ${short(first)} first (the next item builds on it meanwhile)`)
    shipping = w.ship(first, '')
    base = first
  }
  try {
    for (;;) {
      const agyPass = w.agyOn()                       // read once a pass
      if (w.came(w.stop)) {
        if (!(await finish())) return 'stopping'
        return stopped(w, 'stopped (STOP file)')
      }
      const vip = w.vipItem?.() ?? null               // a VIP mark: past the usage gate and the Bugs wait (your Pause still holds it)
      vipPastGate(w, vip, agyPass)
      if (!agyPass && !vip && !w.gate()) {          // an Antigravity build spends none of the week
        if (!(await finish())) return 'stopping'
        gateWait(w)
        continue
      }
      if (!lock.take(w)) {                          // another Mac builds: its queue changes too
        if (!(await finish())) return 'stopping'
        lock.wait(w)
        continue
      }
      if (w.lane === '') {                          // the feature runner: no new item and no push while Bugs wait
        const bugs = vip ? 0 : bugsLooked(w)
        held = false
        if (bugs) {
          if (!(await finish())) return 'stopping'
          napStop(w, IDLE_WAIT, () => !!w.vipItem?.())
          continue
        }
      }
      w.fetch()
      if (base && !start && w.onMain(base)) base = ''   // its item shipped: main's list is the one to read
      const from = start || base || w.mainHead()
      start = ''
      const added = applyInbox(w)                   // new items, put into the queue folder
      await w.groom(w.list, added)                  // an item added (or one left wanted): the groom looks
      const work = w.workAt(from)
      const item = vip?.title ?? work[0]?.title ?? ''   // the item being shipped removed itself there
      if (IDLE[w.lane]) {
        if (!item) {                                // nothing waits: look again in 5 min, from main
          if (!(await finish())) return 'stopping'
          base = ''
          if (idleWait(w, `${IDLE[w.lane]}: waiting for one`, code)) {
            return 'stopped'                        // the restart is asked: STOP is there, the session ends
          }
          continue
        }
        w.setIdle(false)
      }
      if (!item || (!vip && built.stuck(stateOf(work[0])))) {
        if (!(await finish())) return 'stopping'
        if (held) continue                          // the last item was held: it is built again, the queue is not empty
        w.say(item ? `no progress on "${item}" twice: stopping` : 'the queue is empty: done')
        return item ? 'stopping' : 'done'
      }
      w.pull()
      if (w.pauseHere(item)) {                      // its "pause here": it waits there, a look is no build try
        built.again()
        start = from
        continue
      }
      if (!ready(w, w.stop, '', false)) {            // paused, or the health check red: a STOP ends it
        start = from
        continue
      }
      if ((w.vipItem?.() ?? null)?.item !== vip?.item) {   // a mark came (or went) during the wait: pick again, VIPs first
        start = from
        continue
      }
      if (w.claim && !w.claim(item)) {              // the other builder has it: the next pass picks another
        built.again()
        start = from
        continue
      }
      const picked = w.lane === 'testfix' && !vip ? pickBatch(work) : []
      const batch = recheck(w, picked, w.mainHead(), () => w.came(w.stop))   // the tests runner: items passing on main leave with no session
      if (batch.length < picked.length || (picked.length && w.came(w.stop))) {   // or a STOP: the pass top ends it
        built.again()                               // a pass that drops an item is no build try of the first one
        if (!(await finish())) return 'stopping'
        continue
      }
      keep(w, w.dev, nameOf(w.dev), LEFT_BEFORE)
      w.sweep?.('stamp', w.dev)
      w.say(`start: ${item}${shipping ? ' (while the item before is tested)' : ''}`)
      w.turn(item)
      const spec = w.itemSpec?.(item) ?? item
      const end = (await planAndBuild(w, {   // fresh below never fails: an end always comes back
        slug: slugOf(item), noPlan: w.lane === 'refactor', size: batch.length > 1 ? 'M' : inboxItem(work.find((q) => sameTitle(q.title, item))?.text ?? '')?.size ?? '',
        planTask: (file, wrong) => planPrompt(w.planPrompt(), from, w.dev, w.lane, file, wrong, spec) + planBatchNote(batch),
        buildTask: (plan) => buildPrompt(w.prompt(), from, w.dev, w.lane, w.testRules(from), spec,
          w.lane === 'testfix' ? '' : w.partPath(item)) +
          foldNote(w.parts?.(item) ?? 0) +
          batchNote(batch, w.mainHead()) +
          (plan ? planNote(plan, 'FAILED <your item\'s title> · ') : ''),
        fresh: (first) => {                           // what an earlier session left uncommitted goes on a branch
          if (!first) keep(w, w.dev, nameOf(w.dev), LEFT_BEFORE)
          return true
        },
        stage: () => {},                              // the plan and build sessions say it in queue.log themselves
      }))!
      w.sweep?.('used', w.dev)
      // a build cut off (the limit, the network, a STOP) is the same build again: its mark stays; a READY one's goes with
      // its ship (shipReady); else it is over
      if (vip && !end.result.startsWith('READY') && (end.result.startsWith('WAITING') || cannotCheck(end.result) ||
        !(end.stopped || end.limited || end.offline || end.login || end.credit))) w.vipDone?.(vip.item)
      if (end.result.startsWith('READY')) {
        if (batch.length > 1 && !(await retryUnbuilt(batch, from, end.result.split(/\s+/)[1] ?? ''))) return 'stopping'
        if (!(await shipReady(end.result.split(/\s+/)[1] ?? '', item, vip?.item))) return 'stopping'
      } else if (end.result.startsWith('WAITING')) {
        if (!(await finish())) return 'stopping'
        // the maintainer's question: the item to dev/queue/parked/<lane>/ with it, the lane goes on
        const why = end.result.split(' · ').slice(1).join(' · ').trim() || 'no question given'
        if (!w.park('-', `waits for the maintainer: ${why}`, item)) {
          w.say(`stopping: could not park ${item}`)
          return 'stopping'
        }
        base = ''
      } else if (cannotCheck(end.result)) {         // no commit, no retry: parked with its words, the lane goes on
        if (!(await finish())) return 'stopping'
        if (!parkIt('-', cannotCheck(end.result), item, `stopping: could not park ${item}`)) return 'stopping'
      } else if (alreadyBuilt(end.result)) {        // its item is in the base (being shipped): no stop, the next pass picks again
        w.say(`  "${item}" is already in the base: not a failure`)
        start = from
      } else if (end.stopped) {                     // its STOP came while paused: the loop's head ends it
        w.setAside(from)
        start = from
        built.again()
        continue
      } else if (end.limited || end.offline || end.login || end.credit) {   // nothing is lost: the item is built again on the same base
        w.say(end.limited ? `  the account's usage limit: the same item ${end.limitWait.again}`
          : end.credit ? '  the API credit ran out: the same item again'
          : end.login ? '  the login failed: the same item again once it works'   // no nap: the login wait holds the start
          : `  the network or the API is down: the same item again in ${netWait / 60} min`)
        w.setAside(from)
        start = from
        built.again()
        nap(w, end.limited ? end.limitWait.seconds : end.login ? 0 : netWait, w.stop)
        if (!end.limited && !end.login) netWait = Math.min(netWait * 2, LONGEST_NET_WAIT)
        continue
      } else if (w.lane === 'refactor' || (w.lane === 'testfix' && retried(batch[0]?.text ?? ''))) {   // refactor: a miss parks it; testfix: built alone too, the second miss parks it
        if (!(await finish())) return 'stopping'
        const why = `${w.lane === 'refactor' ? 'the build' : 'built alone too, its build'} did not finish: ${end.result || 'no result line'}`
        if (!parkIt('-', why, item, `stopping: could not park ${item}`)) return 'stopping'
      } else {
        if (!(await finish())) return 'stopping'
        w.say('stopping: the build session did not finish')
        return 'stopping'
      }
      nap(w, BETWEEN, w.stop)
    }
  } catch (error) {                                 // node failing midway: the item being shipped ends first; then
    await shipping                                  // the runner stops (untilstop.ts's loopExit says so)
    throw error
  }
}
