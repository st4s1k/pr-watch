// What runs in a lane now and whether it is stuck (reader/hang.ts's rule: past three times its usual time, at least
// 10 min, no new line from the lane, no new step from the session, the Mac's sleep not counted), and how a runner
// ended: one rule for the watchdog (runner/ts/watchdog.ts), which sends a doctor, and the board (doctors.ts), which
// says a lane out of doctors is down. Pure: what is seen comes in as a Look.
import { stamp } from './clock.ts'
import { lastAt, newest, sessionMinutes, shipStage, stepsBy, stuck, usuals, waits } from './hang.ts'
import type { Steps } from './hang.ts'
import { splitLines } from './io.ts'
import type { Note } from './sleep.ts'
import { labels, sessionsIn, shipRun, type Proc } from './procs.ts'
import { parse, suiteMinutes } from './testsjob.ts'
import { LANES, type Lane } from './watchlanes.ts'

export type Look = {
  lines: string[]                                   // the lane's own lines (watchlanes.ts)
  log: string[]                                     // queue.log, all of it
  now: Date
  table: Proc[]                                     // every process (ps)
  tree: Set<string>                                 // the lane's: its tmux session's and all under them
  held: boolean                                     // no Claude session starts: a Pause, the health check red
  theirLock: boolean                                // the other runner holds the ship lock: its turn to push and release
  lock: string                                      // what holds the ship lock (pid · command), '' when nothing does
  steps: Steps                                      // each of its sessions' newest step, by its label (<answer>.live)
  report?: Date | null                              // a running suite's report file, written to at (the tee of tests/run.sh)
  asleep: Note[]                                    // the Mac's sleep, noted at each look, the newest now (sleep.ts)
  yields?: boolean                                  // a ticket session waits for the Mac: the runners hold, never stuck
  heldAt?: Date | null                              // when the watchdog last saw the sessions held: held time is no run time
  born?: Date | null                                // when the watchdog first saw the newest process of the lane's tree
}

// What is seen of every lane at one look: queue.log and each lane's lines (watchlanes.ts), the processes, whether the
// sessions are held, the ship lock's pid and what holds it, the Mac's sleep, whether the runners yield to a ticket
// session that waits for the Mac
export type Seen = { log: string[]; own: Record<string, string[]>; table: Proc[]; held: boolean; now: Date; pid: string
  lock: string; asleep: Note[]; yields?: boolean; heldAt?: Date | null; firstSeen?: Record<string, number> }

// What is seen of one lane: its lines, its processes (<treeOf>: a lane's tmux session's and all under them), its
// sessions' newest steps (<stepsOf>: a session's <answer>.live), and whether the other runner holds the ship lock (its
// turn; a holder that is no runner's, a cut or a push by hand, may be stuck itself)
export function lookOf(l: Lane, s: Seen, treeOf: (o: Lane) => Set<string>, stepsOf: (answer: string) => string,
  mtimeOf: (path: string) => number | null = () => null): Look {
  const tree = treeOf(l)
  const theirs = (o: Lane) => o.runner && o.key !== 'tools' && o.key !== l.key && treeOf(o).has(s.pid)
  const sessions = sessionsIn(s.table, tree).map((x) => ({ label: x.label, steps: splitLines(stepsOf(x.answer)) }))
  const steps = stepsBy(sessions, s.now)            // a session that works is no hang, though its lane is quiet
  const report = reportOf(s.table, tree, mtimeOf)
  const seenAt = [...tree].map((pid) => s.firstSeen?.[pid]).filter((t): t is number => t !== undefined)   // never ps's start time
  const born = seenAt.length ? new Date(Math.max(...seenAt) * 1000) : null
  return { lines: s.own[l.key] ?? [], log: s.log, now: s.now, table: s.table, tree, held: s.held, lock: s.lock, steps, report, born,
    theirLock: !!s.pid && !tree.has(s.pid) && LANES.some(theirs), asleep: s.asleep, yields: s.yields, heldAt: s.heldAt }
}

// The files a running suite or ship's Tests writes to: the tests job's sessions/suite-<sha7>.log (a star for the sha), the report file tests/run.sh tees a suite into (its tee is in the
// lane's tree, the path in its command), and the ship's tests logs (sessions/tests-<sha>.log, and -main.log for the
// rerun on main) beside its cli.mjs. A slow suite writes lines to them all along, though its lane writes none until the
// end; between a ship's two runs the report is gone, the logs stay (2026-10-27: a doctor for a gap of seconds).
export const REPORT = /\btee (\S*pr-watch-run\.\w+\.report)\b/
const TESTS_JOB = /\/runner\/ts\/cli\.mjs tests\b/      // the tests job: its suite writes sessions/suite-<sha7>.log
const SHIP = /\/runner\/ts\/cli\.mjs ship ([0-9a-f]{7,40})\b/
export function lifeFiles(table: Proc[], tree: Set<string>): string[] {
  const files: string[] = []
  for (const p of table) {
    if (!tree.has(p.pid)) continue
    const report = REPORT.exec(p.command)?.[1]
    if (report) files.push(report)
    const at = TESTS_JOB.exec(p.command)?.index
    const job = at === undefined ? undefined : p.command.slice(0, at).split(' ').pop()   // the path before it
    if (job) files.push(`${job}/sessions/suite-*.log`)   // any sha: one suite runs at a time
    const ship = SHIP.exec(p.command)
    const dev = ship && p.command.slice(0, ship.index).split(' ').pop()   // the path before it: the dev folder
    if (ship) files.push(...['', '-main'].map((x) => `${dev}/sessions/tests-${ship[1]!.slice(0, 7)}${x}.log`),
      `${dev}/sessions/cargo-${ship[1]!.slice(0, 7)}.log`)   // the cargo check's (nextest writes nothing while it lists)
  }
  return files
}

// When the newest of them was written to; null when none is there
function reportOf(table: Proc[], tree: Set<string>, mtimeOf: (path: string) => number | null) {
  const at = lifeFiles(table, tree).map(mtimeOf).filter((t): t is number => t !== null)
  return at.length ? new Date(Math.max(...at)) : null
}

// A stage or session stuck: since when, what it usually takes, the commit its ship ships, what tells this one from
// the next (the ship's process, a health check's, the time of its line: never a time from ps, a second off at each
// look) and, for a Claude session, its newest step
export type Stuck = { stage: string; since: Date; usual: number; sha: string; id: string; step?: Date | null }

// A line's words, after its time
export const said = (line: string) => line.slice(17)

const STOP = /^(?! ).*(stopping|stopped \(STOP|the queue is empty|no progress on)/   // the maintainer's too
const MAINTAINERS = /stopped \(STOP|the queue is empty/   // the maintainer's stop, or the end: no trouble

// The newest stop in <lines> from line <from> on (from 0): its number and line; null when none, or the maintainer's
export function stopIn(lines: string[], from: number): { n: number; line: string } | null {
  for (let i = lines.length - 1; i >= from; i--) {
    if (!STOP.test(said(lines[i]!))) continue
    return MAINTAINERS.test(said(lines[i]!)) ? null : { n: i, line: lines[i]! }
  }
  return null
}

// The runner said why it ended: its newest line of its own is a stop (the steps under it, indented, are no word of
// its: a doctor's push or park after the maintainer's stop)
export function ended(lines: string[]) {
  const top = [...lines].reverse().find((l) => !said(l).startsWith(' '))
  return !!top && STOP.test(said(top))
}

// A session opened by its last <open> line and not ended by its "<label> session: " line: since when
function openSince(lines: string[], open: RegExp, label: string) {
  for (let i = lines.length - 1; i >= 0; i--) {
    if (said(lines[i]!).startsWith(`  ${label} session: `)) return null
    if (open.test(said(lines[i]!))) return stamp(lines[i]!)
  }
  return null
}

// One that runs since a line's time; a session's with its newest step
const fromLine = (stage: string, since: Date, usual: number, step: Date | null = null): Stuck =>
  ({ stage, since, usual, sha: '', id: String(since.getTime()), step })

// A ship's stage that runs, unless it waits on purpose (a session while held, the other runner's turn at the lock)
function shipping(lane: Lane, k: Look): Stuck[] {
  const ship = lane.key === 'tools' ? null : shipRun(k.table, k.tree)
  const r = ship && shipStage(k.lines, new Date(k.now.getTime() - ship.secs * 1000), usuals(k.lines))
  if (!ship || !r || waits(r, k.held, k.theirLock)) return []
  return [{ stage: r.stage, since: r.since, usual: r.usual, sha: ship.sha, id: `${ship.pid} ${ship.sha}` +
    (r.first ? '' : ` ${r.since.getTime()}`), step: r.session ? k.steps.get(r.session) ?? null : null }]
}

// What runs in the lane now, each since when, with its usual minutes: a ship's stage and a build side by side
function running(lane: Lane, k: Look): Stuck[] {
  if (lane.key === 'health') {                      // cli.mjs health-check, every 30 s: its process, never the file
    const check = k.table.find((p) => k.tree.has(p.pid) && /cli\.mjs health-check\b/.test(p.command))   // (others write it too)
    return check ? [{ stage: 'health check', usual: 0.5, sha: '', id: check.pid,
      since: new Date(k.now.getTime() - check.secs * 1000) }] : []
  }
  if (lane.key === 'tests') {
    const run = parse(k.log).runs.at(-1)
    return run?.open && run.start ? [fromLine('suite', run.start, suiteMinutes(k.log) || 45)] : []
  }
  if (lane.key === 'errors') {
    const since = k.held ? null : openSince(k.lines, /^\d+ new: /, 'triage')
    return since ? [fromLine('triage', since, sessionMinutes(k.lines, 'triage', 10), k.steps.get('triage'))] : []
  }
  const named = labels(k.table)                     // the build session runs: live beside claude says build
  const building = k.table.some((p) => k.tree.has(p.pid) && named.get(p.ppid) === 'build')
  const since = building && !k.held ? openSince(k.lines, /^start: /, 'build') : null
  const build = since ? [fromLine('Build', since, usuals(k.lines).Build, k.steps.get('build'))] : []
  return [...shipping(lane, k), ...build]
}

// Its newest sign of life: its lane's newest line, its session's newest step, or a suite's or a ship's tests' newest report line;
// a Claude session's also the end of the last hold (the maintainer, 2026-10-28: a network pause is no run time)
export const lifeOf = (s: Stuck, k: Look) => newest(lastAt(k.lines), s.step, s.stage === 'suite' || s.stage === 'Tests' || s.stage === 'Push' ? k.report : null,
  s.stage === 'Push' || s.stage === 'Check' ? k.born : null,             // a new process in the lane's tree (a test program) is life too
  s.stage === 'triage' || s.stage === 'Build' ? k.heldAt : null)

// The lane's stage or session stuck now, null when none is: a session whose steps go on is not, nor one that only
// waited for the Mac to wake, nor a lane that holds for a ticket session's wait for the Mac
export const stuckIn = (lane: Lane, k: Look): Stuck | null =>
  k.yields ? null : running(lane, k).find((r) => stuck(k.now, r.since, lifeOf(r, k), r.usual, k.asleep)) ?? null

