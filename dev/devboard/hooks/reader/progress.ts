// One read of everything the runners write, as the board draws it and /progress says it: both PR Watch runners and
// their items in flight, the watchdog, the tests job, the queue and the bugs, releases and what each cost, usage and
// its gate, the pause and the stop, PR Watch's error records the runner triaged, the tools' own queue and runner, the
// sessions and the log's last lines. No tokens. The parts sit beside it; this file puts the read together.
// `json` reads what only the board shows too (the sessions, every release, the log, Stuck, costs) and
// fetches pr-watch's main at most once a minute; without it (/progress) it fetches each time.
import type { BoardData, Bugs } from '../model.ts'
import { webOf } from '../links.ts'
import { hm, iso, isoMinutes, midnight, plusMinutes, round, stamp, when } from './clock.ts'
import { cloneWait } from './clonewait.ts'
import { costsOf } from './cost.ts'
import { builds } from './buildcosts.ts'
import { timed } from './buildtime.ts'
import { heldOf } from './holdsread.ts'
import { building, inbox, laneRunner, planned, releasing, rerunning, RUST_FILES, suites, TESTS_FILES, testing, testsJob } from './building.ts'
import { defaults, versions } from './defaultmodel.ts'
import { doctors, down } from './doctors.ts'
import { errors } from './errors.ts'
import { minutesOf, price } from './expected.ts'
import { flight } from './flight.ts'
import { gaveUp, unstuck } from './hang.ts'
import { originLock } from './originlock.ts'
import { ownCosts } from './owncost.ts'
import { asRecord, exists, out, pastLogLines, readJson, type Io } from './io.ts'
import { modeOf } from './gatemode.ts'
import { failing, holds, lanes, notApplied, paused, RUST, stopped, tagged, TESTFIX, TOOLS } from './lanes.ts'
import { laneDone } from './lanedone.ts'
import { laneLater, lanePark } from './lanepark.ts'
import { lockWait } from './lockwait.ts'
import { readCredit } from './apicredit.ts'
import { after } from './text.ts'
import { filesOf, type Files } from './paths.ts'
import { procs, ps, shipRun, treeOf } from './procs.ts'
import { queue } from './queue.ts'
import { redSystems } from './redsystems.ts'
import { releases, subjectsOf } from './releases.ts'
import { boardReleases } from './boardreleases.ts'
import { sessions } from './sessions.ts'
import { shares } from './shares.ts'
import { readSettings } from './sessionsettings.ts'
import { bugBuildMinutes, buildMinutes, builtWaiting, shipping, sizeKind } from './shipping.ts'
import { quiet, stop } from './stop.ts'
import { notes, SLEEP_FILE } from './sleep.ts'
import { costs, stuck } from './stuck.ts'
import { parse, suiteMinutes } from './testsjob.ts'
import { tools } from './tools.ts'
import { MOST } from './tries.ts'
import { held, lanePauses, pauseAts, usage } from './usage.ts'
import { QUEUE_RUNS, type PauseLane } from './watchlanes.ts'

export type Options = {
  json: boolean                                     // what only the board shows too
  peek?: boolean                                    // leave the time of the last look as it was
  since?: string                                    // released since then (ISO), else today's (the board: since the last look)
  all?: boolean                                     // released in the last 12 h
  kept?: boolean                                    // the window's read: no git fetch, no usage call (board-window/src/slow.rs runs them)
  series?: boolean                                  // the week hour by hour, for the chart or the words under the bar
  given?: { log?: string; work?: string; testsJob?: string; gate?: string }   // other files, for a check of a state
}

// When "since the last look" begins: --since, --all (12 h), the last look kept in state/.progress-seen, else 2 h
async function since(io: Io, f: Files, opts: Options) {
  if (opts.all) return plusMinutes(io.now, -12 * 60)
  const given = opts.since ? iso(opts.since) : null
  if (given) return given
  return iso(((await io.read(f.at('.progress-seen'))) ?? '').trim()) || plusMinutes(io.now, -120)
}

// pr-watch's main and tags, for the releases and the lists: the board at most once a minute (it reads every 5 s)
async function fetch(io: Io, f: Files, json: boolean) {
  const mark = f.at('.progress-fetched')
  if (json) {
    const last = await io.stat(mark)
    if (last && io.now.getTime() - last.mtimeMs < 60000) return
    await io.write(mark, '')
  }
  await io.run(['git', '-C', f.repo, 'fetch', '-q', '--tags'], 20000)
}

// The watchdog: whether it runs, the doctors it used in 12 h (the lane with most, and each lane that used them all),
// what it said last and since the last look
async function watchdog(io: Io, f: Files, log: string[], running: boolean, start: Date) {
  const saidBy = log.filter((l) => l.includes(' watchdog: '))
  const last = saidBy[saidBy.length - 1]
  const { most, full } = await doctors(io, f)
  return { running, doctors: most, doctors_max: MOST, full,
    last: last ? last.slice(11, 16) + ' ' + after(last, 'watchdog: ') : '',
    since: saidBy.filter((l) => (stamp(l)?.getTime() ?? 0) > start.getTime()).map((l) => after(l.slice(11), 'watchdog: ') + ' (' + l.slice(11, 16) + ')') }
}

// `from`: from when `released` is told, in words: "today", "since 08:00", "since yesterday 22:00"
export async function read(io: Io, opts: Options): Promise<{ data: BoardData; from: string }> {
  const f = filesOf(io, opts.given)
  const start = await since(io, f, opts)
  const log = await pastLogLines(io, f.log)
  const { job } = parse(log)
  const { items, bugs: bugLines } = lanes(log, job)       // the feature runner's lines and the bug runner's, apart
  const testLines = tagged(log, TESTFIX)                  // the tests runner's, its tag off
  const rustLines = tagged(log, RUST)                     // the Rust runner's
  const table = await ps(io)
  const tree = await treeOf(io, table, 'pr-watch-bugs')
  if (!opts.kept) await fetch(io, f, opts.json)
  const subjects = subjectsOf(io)
  const after_ = (l: string) => (stamp(l)?.getTime() ?? 0) > start.getTime()
  const today = !(opts.json || opts.since || opts.all)   // /progress tells today's releases (specs/progress-format.txt), else
  const from = today ? midnight(io.now) : start            // since --since, in --all's 12 h, or since the last look (the board)
  const told = (l: string) => (today ? (stamp(l)?.getTime() ?? 0) >= from.getTime() : after_(l))
  const durations = [...items.join('\n').matchAll(/Ran \d+ tests in ([\d.]+)s/g)].map((m) => Number(m[1])).slice(-3)
  const { mine, jobs } = await suites(io, table)
  const { costs: spent, save } = await costsOf(io, f)
  const testTree = await treeOf(io, table, TESTS_FILES.tmux)
  const rustTree = await treeOf(io, table, RUST_FILES.tmux)
  const trees = { bugs: tree, testfix: testTree, tools: await treeOf(io, table, 'pr-watch-tools-runner'), rust: rustTree }
  const others = new Set([...trees.tools, ...testTree, ...rustTree])       // the feature runner's own: none of the other runners'
  const queueTree = await treeOf(io, table, 'pr-watch-queue')
  const people = opts.json ? await sessions(io, f, table, trees, spent, true) : { own: [], other: [], elsewhere: 0, away: [] }
  const test = await testing(io, mine, durations)
  const build = await building(io, items, table, people.own, tree, false, others)
  const tested = test ? (await out(io, 'git', '-C', f.test, 'rev-parse', 'HEAD')).slice(0, 7) : ''
  const running = procs(table, new RegExp(QUEUE_RUNS)).some((p) => !tree.has(p.pid) && !testTree.has(p.pid) && !rustTree.has(p.pid))   // a hand push or ship too
  const restarting = await planned(io, 'pr-watch-queue')    // run-queue.sh restart: stops after its item, starts at once
  const last = items[items.length - 1] || ''
  const data: BoardData = {
    now: hm(io.now),
    released: await releases(io, subjects, log.filter((l) => l.includes(' released v') && stamp(l) && told(l))),
    settled: items.filter((l) => stamp(l) && after_(l) && /  (parked "|flaky: )/.test(l)).map((l) => l.slice(16).trim()),
    testing: test, rerunning: rerunning(mine), releasing: releasing(table, tree, false, testTree), building: build,
    waiting: builtWaiting(items, build, tested), inbox: await inbox(io, f.inbox),
    runner: { running: running || restarting, last: last.slice(11), paused: paused(items), holds: holds(items),
      restarting, stopped: running || restarting ? null : await stopped(io, items), waits: lockWait(items),
      bugs_wait: Number(await io.read(f.at('.queue-bugs-wait'))) || 0 },
    failing: failing(items), not_applied: notApplied(log, io.now), systems: redSystems(log, io.now),
    tests_job: await testsJob(io, log, table, jobs, f.testsJob),
    watchdog: await watchdog(io, f, log, procs(table, /run-queue.sh watch/).length > 0, start),
    api_credit: await exists(io, f.at('api-key.on')), cloud_on: await exists(io, f.at('cloud.on')),
    antigravity_on: await exists(io, f.at('antigravity.on')), antigravity_until: Number(await io.read(f.at('antigravity-until'))) || null,
    credit: await readCredit(io, f.at('api-credit.json')), clone_wait: await cloneWait(io, f.at('live-wait.json')),
    usage: await usage(io, f, opts.series, opts.kept), pause: await held(io, f), lane_pauses: await lanePauses(io, f),
    pause_at: await pauseAts(io, f),
  }
  if (modeOf(asRecord(await readJson(io, f.gate))) === 'whole') data.runner.paused = null   // the whole week: the gate holds nothing, whatever an old line says
  data.runner.stopping = running && (await heldOf(io, f, 'app')).held === 'stopped' && !restarting
  const bugs: Bugs & { releasing?: unknown } = await laneRunner(io, bugLines, table, tree, people.own, items)
  const testfix: Bugs & { releasing?: unknown } = await laneRunner(io, testLines, table, testTree, people.own, items, TESTS_FILES)
  const rust: Bugs & { releasing?: unknown } = await laneRunner(io, rustLines, table, rustTree, people.own, items, RUST_FILES)
  const { bugs: bugList, testfix: testList, rust: rustList, ...lists } = await queue(io, f, build?.item ?? null, bugs.building?.item ?? null,
    testfix.building?.item ?? null, rust.building?.item ?? null)
  data.queue = lists
  bugs.queue = { next: bugList, count: bugList.length }
  testfix.queue = { next: testList, count: testList.length }
  rust.queue = { next: rustList, count: rustList.length }
  data.bugs = bugs
  data.testfix = testfix
  data.rust = rust
  if (opts.json) {
    data.sessions = { runner: people.own, other: people.other, elsewhere: people.elsewhere, away: people.away }
    const app = (await releases(io, subjects, log.filter((l) => l.includes(' released v') && stamp(l)).slice(-10))).reverse()
    data.releases = [...app, ...(await boardReleases(io))].sort((a, b) => (b.at ?? 0) - (a.at ?? 0)).slice(0, 10)   // newest first
    data.web = webOf(await out(io, 'git', '-C', f.repo, 'remote', 'get-url', 'origin'))   // where its links go (../links.ts)
    data.log = log.filter((l) => stamp(l)).slice(-30).reverse().map((l) => when(stamp(l)!, io.now) + ' ' + l.slice(17, 240))
    const done = await laneDone(io, f, { queue: items, bugs: bugLines, testfix: testLines, rust: rustLines })   // each app lane's Done
    data.done = done.done
    data.done_seen = done.seen
    data.done_release = done.release
  }
  ;[data.errors, data.errors_counts] = await errors(io, f.errors, log)   // /progress too: one that came back
  data.tools = await tools(io, f, log, table)               // the tools' own queue (dev/queue/tools/), its item in flight, its runner
  const queued = [data.queue?.next, data.bugs?.queue?.next, data.testfix?.queue?.next, data.rust?.queue?.next].flatMap((q) => (q ?? []).map((i) => i.title))
  data.parked = await lanePark(io, f, queued)   // each lane's Parked part
  data.later = await laneLater(io, f)           // and its Later table (the board window's Queue it)
  data.stop = await stop(io, f.stopped)                     // the board's Stop: how, since when, what it waits for
  if (data.stop) quiet(data)                                // stopped by you: no runner's stop is an alarm
  data.origin_lock = await originLock(io, f.at('origin-lock.json'))   // another Mac runs the builds
  const set = await readSettings(io, f.sessions)            // each runner's sessions: model, effort, workflows
  data.settings = set
  const which = await defaults(io, f.answers, set)
  data.default_model = which.model                          // and which model and effort "default" is
  data.default_effort = which.effort
  data.model_versions = await versions(io, f.answers)       // each model row's version and line
  const built = opts.json ? await builds(io, f) : []        // the builds that finished: cost, minutes, size and kind
  if (build) {
    ;[build.size, build.kind] = await sizeKind(io, build.item)
    build.expected = minutesOf(built, build.size, build.kind) ?? buildMinutes(items)   // builds like it, else the runner's
  }
  const bugBuild = bugs.building
  if (bugBuild) bugBuild.expected = minutesOf(built, bugBuild.size || '', bugBuild.kind || '') ?? bugBuild.expected
  data.suite_minutes = suiteMinutes(log)
  data.ship = await shipping(io, items, test ? test.commit : '', data.releasing ?? null, shipRun(table, queueTree))
  const watch = { held: !!data.pause, watched: data.watchdog.running,   // a stuck stage's words (reader/stuckstage.ts),
    asleep: notes((await io.read(f.at(SLEEP_FILE))) ?? '') }   // the Mac's sleep not counted
  const own = (lane: PauseLane) => ({ held: watch.held || !!data.lane_pauses?.[lane] })   // that runner paused on its own
  const lock = ((await io.read(f.at('.ship.lock/pid'))) ?? '').trim()   // the other runner's turn to push and release
  data.flight = await flight(io, items, { ...data, ...watch, ...own('queue'), testing: test, building: build, ship: data.ship,
    rerunning: data.rerunning ?? null, releasing: data.releasing ?? null, waiting: data.waiting ?? null,
    gaveUp: gaveUp(log, 'the runner'), theirLock: tree.has(lock) || testTree.has(lock) || rustTree.has(lock) })
  bugs.flight = await flight(io, bugLines, { testing: null, rerunning: null, building: bugs.building ?? null, ship: bugs.ship ?? null,
    releasing: (bugs.releasing as never) ?? null, waiting: bugs.waiting ?? null, runner: bugs.runner, queue: bugs.queue,
    sessions: data.sessions ?? null, lane: 'bugs', folder: 'pr-watch-bugs', ...watch, ...own('bugs'), gaveUp: gaveUp(log, 'the bug runner'),
    theirLock: queueTree.has(lock) || testTree.has(lock) || rustTree.has(lock) })
  testfix.flight = await flight(io, testLines, { testing: null, rerunning: null, building: testfix.building ?? null, ship: testfix.ship ?? null,
    releasing: (testfix.releasing as never) ?? null, waiting: testfix.waiting ?? null, runner: testfix.runner, queue: testfix.queue,
    sessions: data.sessions ?? null, lane: 'testfix', folder: TESTS_FILES.tmux, ...watch, ...own('testfix'),
    gaveUp: gaveUp(log, 'the tests runner'), theirLock: queueTree.has(lock) || tree.has(lock) || rustTree.has(lock) })
  rust.flight = await flight(io, rustLines, { testing: null, rerunning: null, building: rust.building ?? null, ship: rust.ship ?? null,
    releasing: (rust.releasing as never) ?? null, waiting: rust.waiting ?? null, runner: rust.runner, queue: rust.queue,
    sessions: data.sessions ?? null, lane: 'rust', folder: RUST_FILES.tmux, ...watch, ...own('rust'),
    gaveUp: gaveUp(log, 'the Rust runner'), theirLock: queueTree.has(lock) || tree.has(lock) || testTree.has(lock) })
  delete bugs.releasing
  delete testfix.releasing
  delete rust.releasing
  await down(io, f, data, table, log, watch.asleep)        // each lane out of doctors: stopped or stuck now
  data.runner.unstuck = unstuck(log, 'the runner', io.now)  // for an hour after the watchdog unstuck a stage
  bugs.runner.unstuck = unstuck(log, 'the bug runner', io.now)
  testfix.runner.unstuck = unstuck(log, 'the tests runner', io.now)
  rust.runner.unstuck = unstuck(log, 'the Rust runner', io.now)
  if (opts.json) {
    const paid = await costs(io, items, f.repo)             // what each release shipped cost
    const paidBugs = await costs(io, bugLines, f.repo)      // each runner's own: a fix session follows its own lane's check
    const bySubject = { ...paid.by_subject, ...paidBugs.by_subject }
    for (const r of data.releases || []) {
      const each = (await subjects(r.tag)).map((s) => bySubject[s])
      r.cost = each.some((c) => c) ? round(each.reduce<number>((a, c) => a + (c || 0), 0), 2) : null
    }
    data.stuck = stuck(data)
    price(data, built)                                     // what each queued item is expected to cost, for the fade
    const usual = { queue: buildMinutes(items), bugs: bugBuildMinutes(bugLines, items),
      testfix: bugBuildMinutes(testLines, items), rust: bugBuildMinutes(rustLines, items), tools: buildMinutes(tagged(log, TOOLS)) }
    timed(data, usual, built)                              // and how long each takes to build, for the pause line
    const own = await shares(io, f)                        // each runner's use of the week, by its own sessions
    data.shares = own.shares
    ownCosts(data, own.answered, built)                    // each In flight card's build alone
    await save()
  }
  if (!opts.peek) await io.write(f.at('.progress-seen'), isoMinutes(io.now))
  return { data, from: today ? 'today' : 'since ' + when(from, io.now) }
}
