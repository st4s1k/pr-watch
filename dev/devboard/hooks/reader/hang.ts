// A stage or a session is stuck (the maintainer, 2026-10-08: "yes" to a step far past its usual time showing as
// stuck): it runs past three times its usual time, at least 10 min, and its lane wrote no line for that long either,
// nor its Claude session a line in its <answer>.live. The Mac's sleep is no run time (reader/sleep.ts).
// One rule for the watchdog (lanehang.ts), which acts on it, and the In flight cards, which show it amber.
// What each stage usually takes comes from the last ships and builds in queue.log. Pure, no $.
import { local, median, round, secondsBetween, stamp } from './clock.ts'
import { buildMinutes, medians, PUSHED } from './shipping.ts'
import { sleptBetween, type Note } from './sleep.ts'

export const TIMES = 3                              // past three times its usual time
export const LEAST = 10                             // and at least 10 min
const AHEAD = 5 * 60000                             // a step up to 5 min after now is today's, written as it was read

// Minutes after which a stage that usually takes <usual> minutes is stuck
export const stuckAfter = (usual: number) => Math.max(LEAST, TIMES * usual)

// A time in hours and minutes: "52 min", "3 h 52 min", "4 h"
export function hoursMinutes(minutes: number) {
  const m = Math.max(0, Math.floor(minutes))
  if (m < 60) return m + ' min'
  return Math.floor(m / 60) + ' h' + (m % 60 ? ' ' + (m % 60) + ' min' : '')
}

// What a stage usually takes, in words: "usually under 1 min", "usually 4 min"
export const usually = (usual: number) => (usual < 1 ? 'usually under 1 min' : 'usually ' + hoursMinutes(usual))

// The watchdog's own lines, the groom's and the docs sweep's: no lane wrote them
export const NOT_A_LANE = /^.{17}(watchdog|groom|docs sweep): /

// The time of a lane's newest line, null when it has none
export function lastAt(lines: string[]) {
  for (let i = lines.length - 1; i >= 0; i--) {
    const at = stamp(lines[i]!)
    if (at && !NOT_A_LANE.test(lines[i]!)) return at
  }
  return null
}

// The newest of a stage's signs of life (its lane's newest line, its session's newest step); null when none
export const newest = (...at: (Date | null | undefined)[]) =>
  at.reduce<Date | null>((a, b) => (b && (!a || b > a) ? b : a), null)

// A session's newest step, as live writes its steps (<answer>.live: "15:54 run    devboard/check.sh"): that time
// today, or yesterday when it is over 5 min later than <now> (a step written while the read ran is today's); null when
// it has none
export function lastStep(steps: string[], now: Date): Date | null {
  for (let i = steps.length - 1; i >= 0; i--) {
    const m = /^(\d\d):(\d\d) /.exec(steps[i]!)
    if (!m) continue
    const at = (back: number) => local(now.getFullYear(), now.getMonth(), now.getDate() - back, +m[1]!, +m[2]!, 0, 0, now)
    return at(0).getTime() > now.getTime() + AHEAD ? at(1) : at(0)
  }
  return null
}

// Each session's newest step in a lane, by its label (live's: build, fix, rebase, triage). A build that reviews
// its diff, a new step every minute, is no hang, though its lane writes no line (three false alarms on 2026-10-08)
export type Steps = Map<string, Date | null>

// Of a lane's sessions (each its label and its steps), the newest step of each label
export function stepsBy(sessions: { label: string; steps: string[] }[], now: Date): Steps {
  const by: Steps = new Map()
  for (const s of sessions) by.set(s.label, newest(by.get(s.label), lastStep(s.steps, now)))
  return by
}

// The minutes from <since> to <now> the Mac was awake (<asleep>: the watchdog's notes of its sleep, reader/sleep.ts)
export const awake = (since: Date, now: Date, asleep: Note[] = []) =>
  secondsBetween(since, now) / 60 - sleptBetween(asleep, since, now)

// Stuck: running since <since> past its usual time, quiet as long: no new line from its lane, no new step from its
// session (its newest sign of life at <last>). The Mac's sleep in that time does not count: a stage is stuck only after
// three times its usual time awake
export const stuck = (now: Date, since: Date, last: Date | null, usual: number, asleep: Note[] = []) =>
  awake(last && last > since ? last : since, now, asleep) >= stuckAfter(usual)

const SYSTEMS_MINUTES = 70                          // the run on the three systems: 60 min at most, and its reading (runner/ts/systems.ts)
const middle = (xs: number[], none: number) => (xs.length ? round(median(xs.slice(-10)), 1) : none)

// The usual minutes of one kind of session (build, fix, triage) in a lane's lines: its start ("since …Z" in its
// line) to its end line; <none> when it never ran
export function sessionMinutes(lines: string[], label: string, none: number) {
  const took: number[] = []
  const said = new RegExp(`  ${label} session: .* since (\\d{4}-\\d\\d-\\d\\dT[\\d:]+Z)`)
  for (const l of lines) {
    const m = said.exec(l)
    const at = stamp(l)
    if (m && at) took.push(Math.max(0, secondsBetween(new Date(m[1]!), at) / 60))
  }
  return middle(took, none)
}

// The usual minutes of a ship's check: its build's READY to its "parses" line (under 1 min, as a rule)
function checkMinutes(lines: string[]) {
  const ready = new Map<string, Date>()
  const took: number[] = []
  for (const l of lines) {
    const at = stamp(l)
    const r = /build session: READY (\w{7})/.exec(l)
    const p = /  (\w{7}) (?:parses|does not parse)/.exec(l)
    if (at && r) ready.set(r[1]!, at)
    else if (at && p && ready.has(p[1]!)) took.push(secondsBetween(ready.get(p[1]!)!, at) / 60)
  }
  return middle(took, 1)
}

// The usual minutes of a ship's changed-file tests: their "runs" line to their "passes" or "fails" line (5 min when
// none ran)
function testsMinutes(lines: string[]) {
  const began = new Map<string, Date>()
  const took: number[] = []
  for (const l of lines) {
    const at = stamp(l)
    const m = /  (\w{7}) (runs|passes|fails) its changed files' tests/.exec(l)
    if (!at || !m) continue
    if (m[2] === 'runs') began.set(m[1]!, at)
    else if (began.has(m[1]!)) took.push(secondsBetween(began.get(m[1]!)!, at) / 60)
  }
  return middle(took, 5)
}

// The usual minutes of a ship's cargo tests: their "runs cargo" line to their "passes cargo" or "fails cargo" line
// (25 min when none ran)
function cargoMinutes(lines: string[]) {
  const began = new Map<string, Date>()
  const took: number[] = []
  for (const l of lines) {
    const at = stamp(l)
    const m = /  (\w{7}) (runs|passes|fails) cargo/.exec(l)
    if (!at || !m) continue
    if (m[2] === 'runs') began.set(m[1]!, at)
    else if (began.has(m[1]!)) took.push(secondsBetween(began.get(m[1]!)!, at) / 60)
  }
  return middle(took, 25)
}

export type Usual = { Build: number; Check: number; Cargo: number; Tests: number; Fix: number; Push: number; Release: number }

// What each stage of a lane usually takes, in minutes
export function usuals(lines: string[]): Usual {
  const { push, release } = medians(lines)
  return { Build: buildMinutes(lines) || 30, Check: checkMinutes(lines), Cargo: cargoMinutes(lines), Tests: testsMinutes(lines), Fix: sessionMinutes(lines, 'fix', 20), Push: push,
    Release: release }
}

// A ship's stage: since when, its usual minutes, the Claude session it is (a fix, a rebase: it waits while the
// sessions are held; its steps are its signs of life) and whether it began with the ship itself (its time from ps, a
// second off at each look)
export type Running = {
  stage: 'Check' | 'Tests' | 'Push' | 'Release'; since: Date; usual: number; session?: 'fix' | 'rebase'; first?: boolean
}

// The stage a ship that runs since <start> is in, from its lane's lines since then: its check (a fix session after a
// check that failed), its changed files' tests (the Push starts when they end), its push (a rebase session after a clash), its release; null while it waits on purpose (GitHub
// not reachable, the usage limit)
export function shipStage(lines: string[], start: Date, u: Usual): Running | null {
  const from = Math.floor(start.getTime() / 60000) * 60000   // the log's times are whole minutes
  let r: Running | null = { stage: 'Check', since: start, usual: u.Check, first: true }
  for (const l of lines) {
    const at = stamp(l)
    if (!at || at.getTime() < from) continue
    if (/  \w{7} (?:does not parse|fails test_docs|fails cargo|fails on \w|fails its changed files' tests)/.test(l)) {
      r = { stage: 'Check', since: at, usual: u.Fix, session: 'fix' }
    }
    else if (/  the fix session did not finish: one more/.test(l)) r = { stage: 'Check', since: at, usual: u.Fix, session: 'fix' }   // the next fix session
    else if (/  fix session: /.test(l)) r = { stage: 'Check', since: at, usual: u.Check }
    else if (/  \w{7} clashes with main/.test(l)) r = { stage: 'Push', since: at, usual: u.Fix, session: 'rebase' }
    else if (/  \w{7} runs its changed files' tests/.test(l)) r = { stage: 'Tests', since: at, usual: u.Tests }
    else if (/  \w{7} runs on the three systems/.test(l)) r = { stage: 'Check', since: at, usual: SYSTEMS_MINUTES }
    else if (/  \w{7} runs cargo/.test(l)) r = { stage: 'Check', since: at, usual: u.Cargo }
    else if (/  \w{7} parses|  \w{7} passes cargo|  \w{7} on windows, linux, macos: green|  \w{7} passes its changed files' tests|  \w{7} replayed over main/.test(l)) r = { stage: 'Push', since: at, usual: u.Push }
    else if (PUSHED.test(l)) r = { stage: 'Release', since: at, usual: u.Release }
    else if (/  push failed \(GitHub|the usage limit stopped the fix session/.test(l)) r = null
  }
  return r
}

// A ship's stage that waits on purpose, not stuck: a Claude session while the sessions are held (a Pause, the
// network down), a push or a release while the other runner holds the ship lock (<theirs>)
export const waits = (r: Running, held: boolean, theirs: boolean) =>
  (!!r.session && held) || (theirs && r.stage !== 'Check')

// The watchdog gave up on that lane's stuck stage: its newest stuck line says "left for the maintainer"
export function gaveUp(log: string[], name: string) {
  for (let i = log.length - 1; i >= 0; i--) {
    if (new RegExp(`watchdog: ${name} \\w+ (un)?stuck`).test(log[i]!)) return log[i]!.includes('left for the maintainer')
  }
  return false
}
