// The feature, bug and tests runners' loop (it was run-queue.sh's loop): one queue item at a time, item N+1 built on item N
// while N ships beside it (one build and one ship at a time). Each pass: STOP, the usage gate, the lock on origin
// (originlock.ts: one Mac builds), the daily docs sweep (docsweep.ts), the inbox on the base (inbox.ts), the groom
// after an add (groom.ts), the first item of the runner's list, the waits (waits.ts), one build session in
// ../pr-watch; READY ships it beside the next build (ship.ts, in a node of its own, as bash's ( ship ) &).
// It ends when the queue is empty, at STOP, when an item does not move twice (inbox.ts's itemState the same), or
// after two parked items in a row; the bug runner and the tests runner wait for an item instead of ending (the tests
// runner's items are the tests job's, in dev/tests-work.md; before each it waits while the load is over its limit, and
// the first time it moves the tests job's old items from Bugs: loadwait.ts, tests-move.py). A session stopped by the
// account's usage limit or the network is built again later on the same base, never parked. The queue change a pass
// took (the inbox, the list's order) is on main before its build starts, pushed alone once the item being shipped has
// shipped or parked (2026-10-07: a build cut by the usage limit took five queue changes with it); its inbox files move
// to done only then. Before each build, what its build folder has uncommitted goes on a branch (keep.ts), so a build
// never meets an earlier one's leftovers. An item of size M or larger has a plan session first and its build follows
// the plan, a failed build gets one more on Opus (plan.ts). With the lane's cloud setting on, a cloud session builds the
// item instead and its branch is shipped the same way (appcloud.ts). Pure: the runner's world comes in as a BuildWorld,
// the real one in buildworld.mjs.
import { tagOf } from '../../devboard/hooks/reader/items.ts'
import { appCloud } from './appcloud.ts'
import type { CloudWorld } from './cloud.ts'
import { applyInbox, firstItem, itemState, type InboxWorld, type SaveWorld } from './inbox.ts'
import { keep, LEFT_BEFORE, type KeepWorld } from './keep.ts'
import { loadWait, type LoadWorld } from './loadwait.ts'
import { nameOf, short, shown, slugOf } from './names.ts'
import { BETWEEN, gateWait, idleWait, lockGate, stopped, tries, type LoopEnd, type PassWorld } from './pass.ts'
import { planAndBuild, planNote, type PlanWorld } from './plan.ts'
import { nap, ready } from './waits.ts'

export const NET_WAIT = 300                         // before the same item again after the network dropped, doubled
export const LONGEST_NET_WAIT = 3600                // each time up to an hour
export const MOST_PARKS = 2                         // items parked in a row before the runner stops

export type BuildWorld = InboxWorld & Pick<SaveWorld, 'fetch' | 'mainHead'> & PassWorld &
  Pick<PlanWorld, 'read' | 'planFile' | 'session'> &
  Pick<LoadWorld, 'load' | 'loadLimit'> & CloudWorld & {
  lane: string                                      // '' the feature runner, bugs the bug runner, testfix the tests runner
  dev: string                                       // its build folder: ../pr-watch-work/dev (/bugs, /testfix)
  list: string                                      // its list: Queue (Bugs; the tests runner's own file's Queue)
  queueFile: string                                 // the first word of its queue commits: WORK.md (tests-work.md)
  moveTests(): string                               // the tests job's items moved from Bugs once: its line, '' done
                                                    // before (tests-move.py; the tests runner's start only)
  onMain(sha: string): boolean                      // the commit is already on origin/main (its item shipped)
  devTree(): void                                   // the build folder there (a worktree of ../pr-watch)
  groom(list: string, added: string[]): Promise<unknown>   // the groom after an add (groom.ts)
  turn(item: string): void                          // groom.py turn: the list's turn moves on past the item started
  docs(): Promise<unknown>                          // the daily docs sweep (docsweep.ts)
  subject(sha: string): string
  queueBase(sha: string): void                      // state/.queue-base[-<lane>]: Stop now's save (stop.ts)
  workAt(sha: string): string                       // WORK.md as of that commit
  pull(): void                                      // ../pr-watch pulled, a fast-forward only
  prompt(): string                                  // runner/prompt.md
  planPrompt(): string                              // runner/prompt-plan.md
  testLater(): boolean                              // state/.test-later: builders write tests and run none
  ship(sha: string, title: string): Promise<string>   // shipped beside the next build: shipped, parked, unpushed
                                                    // or else; <title>: its item's as the build started ('': by
                                                    // its subject)
  lastShipped(): string                             // state/.shipped (.shipped-bugs): the sha this runner put on main
  replay(dir: string, sha: string, onto: string, from: string): Promise<string>   // rebase.ts's: the new sha or ''
  park(sha: string, why: string, title: string): boolean   // park.ts's: under Waiting for the maintainer, the queue
                                                    // goes on; the item found by <title>, as the build started
  pushQueueChange(sha: string, from: string): Promise<string>   // push.ts's: the queue change, <sha> on <from>, on
                                                    // main alone; its sha there, '' when it could not
  pushQueue(): boolean                              // the build folder's HEAD (its item moved down) pushed to main
  setAside(base: string): void                      // what the build left stashed, the build folder back at <base>
  keepWork: KeepWorld['keepWork']                   // keep.ts's: what the build folder has uncommitted, on a branch
}

const BUG_NOTE = ' You are the BUG runner: your build folder is ../pr-watch-work/bugs wherever the steps say ' +
  '../pr-watch-work/dev (never touch ../pr-watch-work/dev: the feature runner builds there), and your item is the first of ' +
  'WORK.md\'s "## Bugs (in order)" list, not the Queue: remove it from that list when you commit, as the steps say ' +
  'for the Queue.'

const TESTS_RUNNER_NOTE = ' You are the TESTS runner: your build folder is ../pr-watch-work/testfix wherever the ' +
  'steps say ../pr-watch-work/dev (never touch ../pr-watch-work/dev or /bugs: other runners build there), and your item is ' +
  'the first of dev/tests-work.md\'s "## Queue (in order)", not WORK.md\'s: take it out with `ship.py ' +
  '../pr-watch-work/testfix --changelog <file> --remove "<item title>"` as the steps say (it finds the item in ' +
  'dev/tests-work.md); no `--in-progress` (that file has no In progress). A test of the app is yours to fix; dev/ is ' +
  'otherwise not.'

// The lane's note in the build prompt, after the base: what is different for that runner ('' the feature runner)
const LANE_NOTE: Record<string, string> = { bugs: BUG_NOTE, testfix: TESTS_RUNNER_NOTE }

const TEST_LATER = '\n\nTEST FIRST, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-13: "should we ' +
  'use TDD", then "yes, queue both", after the bug list filled with tests written but never run): write each new or ' +
  'changed test first, run only it (`TEST_JOBS=4 tests/run.sh <module>.<Class>.<test>`), see it fail for the item\'s ' +
  'reason, make the change, run it again and see it pass; a test that cannot fail first says why in the commit. No ' +
  'full suite, no whole module, not the tour\'s page test: the runner checks that your scripts parse, then releases; ' +
  'the tests job tests each release beside the builds (its changed files\' tests, the full suite once a night) and ' +
  'queues what fails as bug items. Two ' +
  'exceptions: a move-out (its title starts "Move-out:") runs every test module that covers the code it moves, ' +
  'after the move, big ones too, and each one that fails runs again alone on your base commit: one that fails there ' +
  'the same way was broken before (the maintainer, 2026-10-13 and 2026-10-15); the item "The full suite runs in under 15 min" runs ' +
  'tests, as its spec says.'

// What the tests runner does instead of TEST_LATER: its item is one failing test (or one test file), so it runs that file
// and never more (the maintainer, 2026-10-21: "it runs only the failing test's file to confirm a fix, never the full
// suite"; the full suite is the tests job's)
const TESTS_NOTE = '\n\nRUN ONE FILE, overrides steps 3 and 5 on running tests (the maintainer, 2026-10-21, on the tests ' +
  'runner: "it runs only the failing test\'s file to confirm a fix, never the full suite"): find why the test fails ' +
  '(`TEST_JOBS=4 nice -n 10 tests/run.sh <module>.<Class>.<test>` alone), fix the code or the test so it passes for the ' +
  'right reason, then run that test\'s module once: `TEST_JOBS=4 nice -n 10 tests/run.sh <module>`. Never the whole ' +
  'suite and never a whole other module; the tests job tests the release.'

// The build session's task, word for word as the bash said it: runner/prompt.md, then the runner's note
export const buildPrompt = (prompt: string, base: string, dev: string, lane: string, testLater: boolean,
  item: string) => `${prompt.replace(/\n+$/, '')}\n\nRUNNER NOTE, overrides step 1's base: build on commit ${base}, ` +
  `not origin/main: \`git -C ${shown(dev)} checkout -B <branch> ${base}\`.${LANE_NOTE[lane] ?? ''} It holds the ` +
  'items before yours; one of them may still be tested and pushed meanwhile: do not wait for it and do not push. ' +
  'Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the checkout (this folder\'s may be one item behind).' +
  `${lane === 'testfix' ? TESTS_NOTE : testLater ? TEST_LATER : ''}\n\nYour item: ${item}`

const PLAN_NOTE: Record<string, string> = {
  bugs: 'You are the BUG runner: your folder is ../pr-watch-work/bugs wherever the steps say ../pr-watch-work/dev, ' +
    'and your item is the first of WORK.md\'s "## Bugs (in order)" list. ',
  testfix: 'You are the TESTS runner: your folder is ../pr-watch-work/testfix wherever the steps say ' +
    '../pr-watch-work/dev, and your item is the first of dev/tests-work.md\'s "## Queue (in order)": a failing test, ' +
    'to be run alone (`tests/run.sh <module>.<Class>.<test>`), never the full suite. ',
}

// The plan session's task: runner/prompt-plan.md, then the runner's note (the base to read the code at, the plan's file,
// the build's words when it found the last plan wrong)
export const planPrompt = (prompt: string, base: string, dev: string, lane: string, file: string, wrong: string,
  item: string) => `${prompt.replace(/\n+$/, '')}\n\nRUNNER NOTE: read the code at commit ${base}, not origin/main: ` +
  `\`git -C ${shown(dev)} checkout --detach ${base}\` (a checkout to read in; edit and commit nothing there). ` +
  `${PLAN_NOTE[lane] ?? ''}Read WORK.md and DECISIONS.md from ` +
  `${shown(dev)} after the checkout. Write the plan to ${file}.` +
  `${wrong ? ` The build found your last plan wrong: ${wrong}. Correct the plan.` : ''}\n\nYour item: ${item}`

// The loop until it ends; <first>: a built commit to ship first while the next item builds on it ('': none)
export async function buildLoop(w: BuildWorld, first: string): Promise<LoopEnd> {
  const built = tries()
  const lock = lockGate()
  let netWait = NET_WAIT
  let base = ''                                     // the item being shipped: the next one builds on it
  let start = ''                                    // a base not built on yet: the next pass starts on it
  let parks = 0
  let shipping: Promise<string> | null = null
  const parked = () => {                            // false when two in a row: something larger is wrong
    parks++
    if (parks < MOST_PARKS) return true
    w.say('stopping: two items parked in a row')
    return false
  }
  const finish = async () => {                      // the item being shipped, waited for; false: the runner stops
    if (!shipping) return true
    const shipped = await shipping
    shipping = null
    if (shipped === 'shipped') parks = 0
    else if (shipped === 'parked') return parked()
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
  const shipReady = async (built: string, item: string) => {   // a built commit, shipped beside the next build
    let sha = built                                 // (false: the runner stops)
    if (!(await finish())) return false
    const shipped = w.lastShipped()
    if (base && shipped !== base) {                 // the item before got a fix, or was replayed over a release
      const moved = await w.replay(w.dev, sha, shipped, base)
      if (!moved) {
        return parkIt(sha, 'it does not rebase onto main after the item before it was fixed or parked', item,
          `stopping: ${short(sha)} does not rebase onto the fixed item before`)
      }
      sha = moved
    }
    shipping = w.ship(sha, item)
    base = sha
    netWait = NET_WAIT
    return true
  }
  w.devTree()
  if (w.lane === 'testfix') {                       // once: the tests job's items still in WORK.md's Bugs come here
    const moved = w.moveTests()
    if (moved) w.say(moved)
  }
  if (first) {
    w.say(`shipping ${short(first)} first (the next item builds on it meanwhile)`)
    shipping = w.ship(first, '')
    base = first
  }
  try {
    for (;;) {
      const cloudPass = w.cloudOn()                   // read once a pass: the gate and the build agree
      if (w.came(w.stop)) {
        if (!(await finish())) return 'stopping'
        return stopped(w, 'stopped (STOP file)')
      }
      if (!cloudPass && !w.gate()) {              // a cloud build spends the cloud credit, not the week
        if (!(await finish())) return 'stopping'
        gateWait(w)
        continue
      }
      if (!lock.take(w)) {                          // another Mac builds: its queue changes too
        if (!(await finish())) return 'stopping'
        lock.wait(w)
        continue
      }
      await w.docs()                                // once a day: a page that no longer matches the app is queued
      w.fetch()
      if (base && !start && w.onMain(base)) base = ''   // its item shipped: main's list is the one to read
      const from = start || base || w.mainHead()
      start = ''
      const taken = applyInbox(w, from, w.queueFile)   // new items, removals, the list's order: in the next item's base
      let used = taken.commit                       // this pass's base
      if (used !== from) {                          // the queue change on main before the build starts
        w.say(w.subject(used))
        if (!(await finish())) return 'stopping'    // the item being shipped first: the change goes on top of it
        used = await w.pushQueueChange(used, from)
        if (!used) {
          w.say('stopping: the queue change did not reach main (its inbox files are kept)')
          return 'stopping'
        }
        w.takeInbox(taken.files)
        base = ''                                   // the item before shipped or parked: main has what it left
      }
      await w.groom(w.list, used !== from ? taken.added : [])   // an item added (or one left wanted): the groom looks
      w.queueBase(used)
      const work = w.workAt(used)
      const item = firstItem(work, w.list)          // the item being shipped removed itself there
      if (w.lane === 'bugs' || w.lane === 'testfix') {
        if (!item) {                                // nothing waits: look again in 5 min, from main
          if (!(await finish())) return 'stopping'
          base = ''
          idleWait(w, w.lane === 'bugs' ? 'no bugs queued: waiting for one' : 'no tests queued: waiting for one')
          continue
        }
        w.setIdle(false)
      }
      if (!item || built.stuck(itemState(work, w.list))) {
        if (!(await finish())) return 'stopping'
        w.say(item ? `no progress on "${item}" twice: stopping` : 'the queue is empty: done')
        return item ? 'stopping' : 'done'
      }
      w.pull()
      if (w.pauseHere(item) || !ready(w, w.stop, '')) {   // its "pause here", paused, or the health check red: a STOP
        // meanwhile ends it
        start = used
        continue
      }
      if (w.lane === 'testfix') {                   // the tests runner starts an item when the Mac is not busy
        loadWait(w)
        if (w.came(w.stop)) {                       // a STOP meanwhile ends it at the loop's head
          start = used
          continue
        }
      }
      keep(w, w.dev, nameOf(w.dev), LEFT_BEFORE)
      w.say(`start: ${item}${shipping ? ' (while the item before is tested)' : ''}`)
      w.turn(item)
      const cloud = cloudPass ? await appCloud(w, item, used, w.list) : null
      if (cloud) {                                  // built in the cloud: its commit ships as a READY, or parks
        if ('parked' in cloud) {
          if (!(await finish())) return 'stopping'
          if (!parkIt(cloud.sha, cloud.parked, item, `stopping: ${short(cloud.sha)} ${cloud.parked}`)) return 'stopping'
        } else if (!(await shipReady(cloud.sha, item))) return 'stopping'
        nap(w, BETWEEN, w.stop)
        continue
      }
      const end = (await planAndBuild(w, {   // fresh below never fails: an end always comes back
        slug: slugOf(item), size: tagOf(work, item)?.size ?? '',
        planTask: (file, wrong) => planPrompt(w.planPrompt(), used, w.dev, w.lane, file, wrong, item),
        buildTask: (plan) => buildPrompt(w.prompt(), used, w.dev, w.lane, w.testLater(), item) +
          (plan ? planNote(plan, 'FAILED <your item\'s title> · ') : ''),
        fresh: (first) => {                           // what an earlier session left uncommitted goes on a branch
          if (!first) keep(w, w.dev, nameOf(w.dev), LEFT_BEFORE)
          return true
        },
        stage: () => {},                              // the plan and build sessions say it in queue.log themselves
      }))!
      if (end.result.startsWith('READY')) {
        if (!(await shipReady(end.result.split(/\s+/)[1] ?? '', item))) return 'stopping'
      } else if (end.result.startsWith('WAITING')) {
        if (!(await finish())) return 'stopping'
        if (w.pushQueue()) w.say('  pushed the queue change')
        base = ''
      } else if (end.stopped) {                     // its STOP came while paused: the loop's head ends it
        w.setAside(used)
        start = used
        built.again()
        continue
      } else if (end.limited || end.offline || end.credit) {      // nothing is lost: the item is built again on the same base
        w.say(end.limited ? `  the account's usage limit: the same item ${end.limitWait.again}`
          : end.credit ? '  the API credit ran out: the same item again'
          : `  the network, the API or the login is down: the same item again in ${netWait / 60} min`)
        w.setAside(used)
        start = used
        built.again()
        nap(w, end.limited ? end.limitWait.seconds : netWait, w.stop)
        if (!end.limited) netWait = Math.min(netWait * 2, LONGEST_NET_WAIT)
        continue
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
