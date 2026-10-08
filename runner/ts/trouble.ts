// What went wrong in a lane, from its own lines in queue.log and its processes (the maintainer, 2026-10-08: "fixing is
// your responsibility, or rather orchestrators responisiblity"): a stop that is not the maintainer's, a release that
// failed, a stage or session stuck (devboard/hooks/reader/hang.ts's rule: past three times its usual time, at least
// 10 min, no new line from the lane). Pure: what the watchdog sees comes in as a Look.
import { stamp } from '../../devboard/hooks/reader/clock.ts'
import { lastAt, sessionMinutes, shipStage, stuck, usuals, waits } from '../../devboard/hooks/reader/hang.ts'
import { labels, shipRun, type Proc } from '../../devboard/hooks/reader/procs.ts'
import { parse, suiteMinutes } from '../../devboard/hooks/reader/testsjob.ts'
import type { Lane } from './watchlanes.ts'

export type Look = {
  lines: string[]                                   // the lane's own lines (watchlanes.ts)
  log: string[]                                     // queue.log, all of it
  now: Date
  table: Proc[]                                     // every process (ps)
  tree: Set<string>                                 // the lane's: its tmux session's and all under them
  held: boolean                                     // no Claude session starts: a Pause, the health check red
  theirLock: boolean                                // the other runner holds the ship lock: its turn to push and release
  lock: string                                      // what holds the ship lock (pid · command), '' when nothing does
}

// A stage or session stuck: since when, what it usually takes, the commit its ship ships, and what tells this one
// from the next (the ship's process, a health check's, the time of its line: never a time from ps, a second off at
// each look)
export type Stuck = { stage: string; since: Date; usual: number; sha: string; id: string }

// A line's words, after its time
export const said = (line: string) => line.slice(17)

const STOP = /^(?! ).*(stopping|stopped \(STOP|the queue is empty|no progress on)/   // the maintainer's too
const MAINTAINERS = /stopped \(STOP|the queue is empty/   // the maintainer's stop, or the end: no trouble
const RELEASE = /^  release (v\S+) failed/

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

// The first release that failed in <lines> from line <from> on: its number, its line and its version
export function releaseIn(lines: string[], from: number): { n: number; line: string; version: string } | null {
  for (let i = from; i < lines.length; i++) {
    const m = RELEASE.exec(said(lines[i]!))
    if (m) return { n: i, line: lines[i]!, version: m[1]! }
  }
  return null
}

// A session opened by its last <open> line and not ended by its "<label> session: " line: since when
function openSince(lines: string[], open: RegExp, label: string) {
  for (let i = lines.length - 1; i >= 0; i--) {
    if (said(lines[i]!).startsWith(`  ${label} session: `)) return null
    if (open.test(said(lines[i]!))) return stamp(lines[i]!)
  }
  return null
}

// One that runs since a line's time
const fromLine = (stage: string, since: Date, usual: number): Stuck => ({ stage, since, usual, sha: '', id: String(since.getTime()) })

// A ship's stage that runs, unless it waits on purpose (a session while held, the other runner's turn at the lock)
function shipping(lane: Lane, k: Look): Stuck[] {
  const ship = lane.key === 'tools' ? null : shipRun(k.table, k.tree)
  const r = ship && shipStage(k.lines, new Date(k.now.getTime() - ship.secs * 1000), usuals(k.lines))
  if (!ship || !r || waits(r, k.held, k.theirLock)) return []
  return [{ stage: r.stage, since: r.since, usual: r.usual, sha: ship.sha,
    id: `${ship.pid} ${ship.sha}` + (r.first ? '' : ` ${r.since.getTime()}`) }]
}

// What runs in the lane now, each since when, with its usual minutes: a ship's stage and a build side by side
function running(lane: Lane, k: Look): Stuck[] {
  if (lane.key === 'health') {                      // health.py, every 30 s: its process, never the file (others
    const check = k.table.find((p) => k.tree.has(p.pid) && /runner\/health\.py/.test(p.command))   // write it too)
    return check ? [{ stage: 'health check', usual: 0.5, sha: '', id: check.pid,
      since: new Date(k.now.getTime() - check.secs * 1000) }] : []
  }
  if (lane.key === 'tests') {
    const run = parse(k.log).runs.at(-1)
    return run?.open && run.start ? [fromLine('suite', run.start, suiteMinutes(k.log) || 45)] : []
  }
  if (lane.key === 'errors') {
    const since = k.held ? null : openSince(k.lines, /^\d+ new: /, 'triage')
    return since ? [fromLine('triage', since, sessionMinutes(k.lines, 'triage', 10))] : []
  }
  const named = labels(k.table)                     // the build session runs: live.py beside claude says build
  const building = k.table.some((p) => k.tree.has(p.pid) && named.get(p.ppid) === 'build')
  const since = building && !k.held ? openSince(k.lines, /^start: /, 'build') : null
  return [...shipping(lane, k), ...(since ? [fromLine('Build', since, usuals(k.lines).Build)] : [])]
}

// The lane's stage or session stuck now, null when none is
export const stuckIn = (lane: Lane, k: Look): Stuck | null =>
  running(lane, k).find((r) => stuck(k.now, r.since, lastAt(k.lines), r.usual)) ?? null

// The processes of the lane, for the doctor: pid, how long it runs, its command's start
export const procsOf = (k: Look) => k.table.filter((p) => k.tree.has(p.pid))
  .map((p) => `${p.pid} · ${Math.floor(p.secs / 60)} min · ${p.command.split('\n')[0]!.slice(0, 160)}`).slice(0, 30)
