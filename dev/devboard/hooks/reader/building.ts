// The two PR Watch runners' processes: the build session and its last note, the suites in ../pr-watch-work/test and the
// release being cut, the tests job's process, a planned restart, and the bug runner and the tests runner each as one
// block (tmux pr-watch-bugs, LANE=bugs: dev/queue/bugs/; tmux pr-watch-testfix, LANE=testfix: dev/queue/tests/; tmux pr-watch-rust, LANE=rust: dev/queue/rust/).
import type { Bugs, Building, FailedTest, Releasing, Rerun, RunnerSession, Testing, TestsJob } from '../model.ts'
import { hm, plusMinutes, round } from './clock.ts'
import { failures } from './failedtests.ts'
import { exists, linesOf, out, readJson, type Io } from './io.ts'
import { heldOf } from './holdsread.ts'
import { holds, paused, startItem, stopped } from './lanes.ts'
import type { LaneId } from './lanetable.ts'
import { lockWait } from './lockwait.ts'
import { filesOf, type Files } from './paths.ts'
import { inFolder, labels, procs, shipRun, underJob, type Found, type Proc } from './procs.ts'
import { bugBuildMinutes, builtWaiting, latestTag, shipping, sizeKind } from './shipping.ts'
import { after, title } from './text.ts'
import { block, parse } from './testsjob.ts'
import { noteOf, tailOf } from './transcript.ts'

// That runner is in a planned restart (run-queue.sh restart: its mark .restart-<tmux session>, younger than 3 h)
export async function planned(io: Io, session: string) {
  const mark = await io.stat(filesOf(io).at('.restart-' + session))
  return !!mark && io.now.getTime() - mark.mtimeMs < 3 * 3600000
}

// The suite runs in ../pr-watch-work/test: an item's, and the tests job's
export async function suites(io: Io, table: Proc[]) {
  const found = await inFolder(io, procs(table, /\/bin\/bash tests\/run\.sh/), filesOf(io).test)
  return { mine: found.filter((p) => !underJob(p.pid, table)), jobs: found.filter((p) => underJob(p.pid, table)) }
}

// The tests failed so far in the full suite of <sha>, from its log as it is written
async function suiteFailures(io: Io, sha: string): Promise<FailedTest[]> {
  const lines = await linesOf(io, filesOf(io).answers + '/suite-' + sha.slice(0, 7) + '.log')
  return failures(lines).map((f) => ({ test: f.klass.replace('tests.', '') + '.' + f.test, error: f.error.slice(0, 200) }))
}

// An item's own full suite (the runner before 2026-10-06); the tests job's is in testsJob()
export async function testing(io: Io, mine: Found[], durations: number[]): Promise<Testing | null> {
  const full = mine.filter((p) => /tests\/run\.sh\s*$/.test(p.command))
  if (!full.length) return null
  const test = filesOf(io).test
  const sha = await out(io, 'git', '-C', test, 'rev-parse', '--short', 'HEAD')
  const took = full[0]!.secs
  const mean = durations.length ? durations.reduce((a, b) => a + b, 0) / durations.length : 0
  return { commit: sha, title: title(await out(io, 'git', '-C', test, 'log', '-1', '--format=%s')), minutes: Math.floor(took / 60),
    seconds: took, expected: durations.length ? round(mean) + 90 : null,
    ends: durations.length ? hm(plusMinutes(io.now, (Math.max(0, mean - took) + 90) / 60)) : '', failed: await suiteFailures(io, sha) }
}

export function rerunning(mine: Found[]): Rerun | null {
  const rerun = mine.find((p) => /tests\/run\.sh( test_[\w.]+)+$/.test(p.command))   // a class, or the failed tests by name
  if (!rerun) return null
  const names = rerun.command.split('run.sh ')[1]!.split(/\s+/).filter(Boolean)
  const byName = names.every((n) => n.split('.').length - 1 === 2)
  return { what: byName ? names.length + ' tests' : names.join(' '), minutes: Math.floor(rerun.secs / 60) }
}

// bin/release.sh cutting a release now for that runner (they take turns): one of <tree>'s runner (<bugs>), or one of no
// runner's but the feature runner's, not under <not> (the other runners' trees)
export function releasing(table: Proc[], tree: Set<string>, bugs = false, not = new Set<string>()): Releasing | null {
  const found = procs(table, /bin\/release\.sh v\d/).filter((p) => tree.has(p.pid) === bugs && !not.has(p.pid))
  if (!found.length) return null
  const m = /release\.sh (v\S+)/.exec(found[0]!.command)
  return { version: m ? m[1]! : '', minutes: Math.floor(found[0]!.secs / 60), seconds: found[0]!.secs }
}

// The tests job: its state file, its lines in the log, its process and the suite it runs now: the run itself until
// its suite line is said (a changed run names its tests too), then the rerun
export async function testsJob(io: Io, log: string[], table: Proc[], jobs: Found[], testsJobFile: string): Promise<TestsJob> {
  const f = filesOf(io)
  const state = await readJson(io, testsJobFile)
  const live: { failed?: number; rerunning?: number } = {}
  const open = parse(log).runs.at(-1)
  if (jobs.length) {
    if (!(open?.open && open.suite)) {
      live.failed = (await suiteFailures(io, await out(io, 'git', '-C', f.test, 'rev-parse', '--short', 'HEAD'))).length
    } else live.rerunning = after(jobs[0]!.command, 'run.sh ').split(/\s+/).filter(Boolean).length
  }
  const latest = await latestTag(io, f.repo)
  const alive = procs(table, /run-queue\.sh tests/).length > 0
  return block(state, log, io.now, alive, live, latest)
}

// The build or plan session of that runner (the feature runner's, or with <bugs> the bug runner's) and its last note;
// <not>: the tools runner's processes (its build is no PR Watch item)
export async function building(io: Io, log: string[], table: Proc[], own: RunnerSession[], tree: Set<string>, bugs = false,
  not = new Set<string>()): Promise<Building | null> {
  const named = labels(table)                       // live beside it says build or plan: its prompt opens with charter.md
  const every = table.filter((p) => (p.command.startsWith('claude -p ') || p.command.startsWith('agy -p '))
    && (named.get(p.ppid) === 'build' || named.get(p.ppid) === 'plan' || p.command.startsWith('claude -p You are a fresh pr-watch')))
  const found = every.filter((p) => tree.has(p.pid) === bugs && !not.has(p.pid))
  const starts = log.filter((l) => l.includes(' start: '))
  if (!found.length || !starts.length) return null
  let note = await noteOf(io, found[0]!.pid)
  if (note === null && every.length === 1) {       // no transcript: live.log, when only one session writes it
    const notes = (await tailOf(io, filesOf(io).live, 1000000)).split('\n').filter((l) => l.slice(0, 12).includes(' note '))
    note = notes.length ? notes[notes.length - 1]!.slice(12).trim() : ''
  }
  const mine = own.find((s) => s.pid === found[0]!.pid)
  return { item: startItem(starts[starts.length - 1]!), minutes: Math.floor(found[0]!.secs / 60), seconds: found[0]!.secs,
    note: note || '', stage: named.get(found[0]!.ppid) === 'plan' ? 'plan' : 'build', label: mine?.label || '', cost: mine?.cost ?? null }
}

// What the waiting runners (bug, tests, Rust) each have of their own: tmux session, lane id (its stop), idle mark, inbox, the
// words its log says with nothing queued
export type LaneFiles = { tmux: string; id: LaneId; idle: string; inbox: (f: Files) => string; empty: string }
export const BUGS_FILES: LaneFiles = { tmux: 'pr-watch-bugs', id: 'bugs', idle: '.bugs-idle', inbox: (f) => f.bugsInbox,
  empty: 'no bugs queued' }
export const TESTS_FILES: LaneFiles = { tmux: 'pr-watch-testfix', id: 'tests', idle: '.testfix-idle',
  inbox: (f) => f.testsInbox, empty: 'no tests queued' }
export const RUST_FILES: LaneFiles = { tmux: 'pr-watch-rust', id: 'rust', idle: '.rust-idle',
  inbox: (f) => f.rustInbox, empty: 'no Rust items queued' }

// The bug runner's or the tests runner's: its state (building, shipping, waiting for an item, paused, stopping, stopped,
// or off: never started), its build and what it ships. <lines>: its own queue.log lines, its tag taken off
export async function laneRunner(io: Io, lines: string[], table: Proc[], tree: Set<string>, own: RunnerSession[], items: string[],
  lane: LaneFiles = BUGS_FILES) {
  const f = filesOf(io)
  const alive = procs(table, /run-queue\.sh loop/).some((p) => tree.has(p.pid))
  const b = await building(io, lines, table, own, tree, true)
  if (b) {
    b.expected = bugBuildMinutes(lines, items)
    ;[b.size, b.kind] = await sizeKind(io, b.item, lane.tmux)
  }
  const rel = releasing(table, tree, true)
  const ship = await shipping(io, lines, '', rel, shipRun(table, tree), lane !== TESTS_FILES)
  const shippingNow = !!(ship && !ship.parked && !(ship.check === 'done' && ship.push === 'done' && ship.release === 'done'))
  const last = lines[lines.length - 1] || ''
  const restarting = await planned(io, lane.tmux)    // a planned restart (run-queue.sh restart): no red stop, no amber
  const stop = alive || restarting ? null : await stopped(io, lines)
  const stopFile = (await heldOf(io, f, lane.id)).held === 'stopped'
  const waits = lockWait(lines)
  let state: string
  if (restarting && (!alive || stopFile)) state = 'restarting'
  else if (!alive) state = stop ? 'stopped' : 'off'
  else if (stopFile) state = 'stopping'
  else if (paused(lines)) state = 'paused'
  else if (b) state = 'building'
  else if (shippingNow) state = 'shipping'
  else if (waits) state = 'running'                       // at the ship lock: not waiting for an item
  else state = last.includes(lane.empty) || (await exists(io, f.at(lane.idle))) ? 'waiting' : 'running'
  const block: Bugs & { releasing: Releasing | null } = {
    runner: { running: alive, state, last: last.slice(11), stopped: stop, paused: paused(lines), holds: holds(lines),
      stopping: state === 'stopping', waits },
    building: b, ship, releasing: rel, waiting: builtWaiting(lines, b), inbox: await inbox(io, lane.inbox(f)),
  }
  return block
}

// The titles of a folder's *.item files, in name order
export async function inbox(io: Io, folder: string) {
  const names = (await io.list(folder)).filter((e) => e.name.endsWith('.item') && !e.name.startsWith('.')).map((e) => e.name).sort((a, b) => Number(a > b) - Number(a < b))
  const titles: string[] = []
  for (const name of names) titles.push(((await io.read(folder + '/' + name)) ?? '').split('**')[1] ?? '')
  return titles
}
