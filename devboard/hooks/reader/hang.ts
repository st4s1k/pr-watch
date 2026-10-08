// A stage or a session is stuck (the maintainer, 2026-10-08: "yes" to a step far past its usual time showing as
// stuck): it runs past three times its usual time, at least 10 min, and its lane wrote no line for that long either.
// One rule for the watchdog (runner/ts/trouble.ts), which acts on it, and the In flight cards, which show it amber.
// What each stage usually takes comes from the last ships and builds in queue.log. Pure, no $.
import { median, round, secondsBetween, stamp } from './clock.ts'
import { buildMinutes, medians, PUSHED } from './shipping.ts'

export const TIMES = 3                              // past three times its usual time
export const LEAST = 10                             // and at least 10 min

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

export const NOT_A_LANE = /^.{17}(watchdog|groom): /    // the watchdog's own lines, the groom's: no lane wrote them

// The time of a lane's newest line, null when it has none
export function lastAt(lines: string[]) {
  for (let i = lines.length - 1; i >= 0; i--) {
    const at = stamp(lines[i]!)
    if (at && !NOT_A_LANE.test(lines[i]!)) return at
  }
  return null
}

// Stuck: running since <since> past its usual time, the lane quiet as long (its newest line at <last>)
export const stuck = (now: Date, since: Date, last: Date | null, usual: number) =>
  secondsBetween(last && last > since ? last : since, now) / 60 >= stuckAfter(usual)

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

export type Usual = { Build: number; Check: number; Fix: number; Push: number; Release: number }

// What each stage of a lane usually takes, in minutes
export function usuals(lines: string[]): Usual {
  const { push, release } = medians(lines)
  return { Build: buildMinutes(lines) || 30, Check: checkMinutes(lines), Fix: sessionMinutes(lines, 'fix', 20), Push: push,
    Release: release }
}

// A ship's stage: since when, its usual minutes, whether it is a Claude session (a fix, a rebase: it waits while the
// sessions are held) and whether it began with the ship itself (its time from ps, a second off at each look)
export type Running = { stage: 'Check' | 'Push' | 'Release'; since: Date; usual: number; session?: boolean; first?: boolean }

// The stage a ship that runs since <start> is in, from its lane's lines since then: its check (a fix session after a
// check that failed), its push (a rebase session after a clash), its release; null while it waits on purpose (GitHub
// not reachable, the usage limit)
export function shipStage(lines: string[], start: Date, u: Usual): Running | null {
  const from = Math.floor(start.getTime() / 60000) * 60000   // the log's times are whole minutes
  let r: Running | null = { stage: 'Check', since: start, usual: u.Check, first: true }
  for (const l of lines) {
    const at = stamp(l)
    if (!at || at.getTime() < from) continue
    if (/  \w{7} does not parse/.test(l)) r = { stage: 'Check', since: at, usual: u.Fix, session: true }
    else if (/  fix session: /.test(l)) r = { stage: 'Check', since: at, usual: u.Check }
    else if (/  \w{7} clashes with main/.test(l)) r = { stage: 'Push', since: at, usual: u.Fix, session: true }
    else if (/  \w{7} parses|  \w{7} replayed over main/.test(l)) r = { stage: 'Push', since: at, usual: u.Push }
    else if (PUSHED.test(l)) r = { stage: 'Release', since: at, usual: u.Release }
    else if (/  push failed \(GitHub|the usage limit stopped the fix session/.test(l)) r = null
  }
  return r
}

// A ship's stage that waits on purpose, not stuck: a Claude session while the sessions are held (a Pause, the
// network down), a push or a release while the other runner holds the ship lock (<theirs>)
export const waits = (r: Running, held: boolean, theirs: boolean) =>
  (r.session && held) || (theirs && r.stage !== 'Check')

// The watchdog gave up on that lane's stuck stage: its newest stuck line says "left for the maintainer"
export function gaveUp(log: string[], name: string) {
  for (let i = log.length - 1; i >= 0; i--) {
    if (new RegExp(`watchdog: ${name} \\w+ (un)?stuck`).test(log[i]!)) return log[i]!.includes('left for the maintainer')
  }
  return false
}

// The watchdog's line once a stuck stage of that lane ran again, in the last hour: "unstuck at 02:31 (Check ran
// 4 h)"; '' when none. <name>: the lane as the watchdog names it ("the bug runner")
export function unstuck(log: string[], name: string, now: Date) {
  for (let i = log.length - 1; i >= 0; i--) {
    const m = new RegExp(`watchdog: ${name} (\\w+) unstuck \\(it ran ([^)]+)\\)`).exec(log[i]!)
    const at = stamp(log[i]!)
    if (!m || !at) continue
    return secondsBetween(at, now) <= 3600 ? `unstuck at ${log[i]!.slice(11, 16)} (${m[1]} ran ${m[2]})` : ''
  }
  return ''
}
