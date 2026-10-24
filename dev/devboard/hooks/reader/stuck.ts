// What waits on nobody in the development flow (Stuck: a runner stopped, a failed test, a lane out of the watchdog's
// doctors, the watchdog off), and what each item cost (its build and fix sessions, by commit subject).
import type { BoardData, StuckRow } from '../model.ts'
import { finished } from '../finished.ts'
import { round } from './clock.ts'
import type { Io } from './io.ts'

const COST = /(build|fix) session: READY ([0-9a-f]{7,40}) .*?· ([\d.]+) M units since \S+ \((\d+) replies\)/
const FAILED = /  (?:suite|quick checks) (\w{7})[ :].*[Ff][Aa][Ii][Ll]|  (\w{7}) (?:does not parse|fails test_docs)/   // its check failed

export type Costs = { by_subject: Record<string, number> }

// Each build and fix session's cost, put on the commit it made; a rebase or a replay keeps the subject, so a released
// commit finds what it cost by its subject. A fix session amends the commit whose check failed just before it: when
// it changed the subject, the build's cost moves to the new one. <log>: the items' lines
export async function costs(io: Io, log: string[], repo: string): Promise<Costs> {
  let made: [string, string, number, string | null][] = []
  let failed: string | null = null
  for (const l of log) {
    const bad = FAILED.exec(l)
    if (bad) failed = bad[1] || bad[2]!
    const m = COST.exec(l)
    if (m) made.push([m[1]!, m[2]!, Number(m[3]), m[1] === 'fix' ? failed : null])
  }
  made = made.slice(-60)
  const shas = [...new Set([...made.map(([, sha]) => sha), ...made.map(([, , , f]) => f).filter((f): f is string => !!f)])].sort((a, b) => Number(a > b) - Number(a < b))
  const subjects = new Map<string, string>()
  if (shas.length) {
    const shown = (await io.run(['git', '-C', repo, 'show', '-s', '--format=%h%x09%H%x09%s', ...shas], 20000)).out
    for (const line of shown.split('\n')) {
      const parts = line.split('\t')
      if (parts.length < 3) continue
      const subject = parts.slice(2).join('\t')
      subjects.set(parts[0]!.slice(0, 7), subject)
      subjects.set(parts[1]!, subject)
    }
  }
  const of = (sha: string) => subjects.get(sha) || subjects.get(sha.slice(0, 7))
  const bySubject: Record<string, number> = {}
  for (const [, sha, c, amended] of made) {
    const subject = of(sha)
    if (!subject) continue
    bySubject[subject] = round((bySubject[subject] ?? 0) + c, 2)
    const before = amended ? of(amended) : undefined
    if (before && before !== subject && before in bySubject) {
      bySubject[subject] = round(bySubject[subject]! + bySubject[before]!, 2)
      delete bySubject[before]
    }
  }
  return { by_subject: bySubject }
}

const row = (key: string, tone: StuckRow['tone'], what: string, since = ''): StuckRow => ({ key, tone, what, since, minutes: null })

// The rows, red first, then amber, oldest first
export function stuck(d: BoardData): StuckRow[] {
  const rows: StuckRow[] = []
  const r = d.runner
  if (!r.running && r.stopped && !finished(r.stopped)) {
    const s = r.stopped
    rows.push(row(`stopped:${s.time}:${s.item}`, 'error', 'runner stopped: ' + (s.why || 'see the log'), s.time || ''))
  }
  for (const f of [...(d.failing || []), ...(d.testing?.failed || [])]) {
    rows.push(row('failed:' + f.test, 'error', f.test.split('.').pop() + ' failed: ' + f.error))
  }
  const b = d.bugs?.runner
  if (b?.stopped && !finished(b.stopped)) {                                  // red: a runner that stopped (the watchdog's doctor looks at it)
    const s = b.stopped
    rows.push(row(`bugs-stopped:${s.time}:${s.item}`, 'error', 'bug runner stopped: ' + (s.why || 'see the log'), s.time || ''))
  } else if (b?.state === 'off' && !d.stop && d.bugs?.queue?.count) {
    const n = d.bugs.queue.count
    rows.push(row('bugs-off', 'warning', n + ' bug' + (n !== 1 ? 's' : '') + ' wait: the bug runner is not running'))
  }
  const t = d.testfix?.runner
  if (t?.stopped && !finished(t.stopped)) {                                  // the tests runner: the same
    const s = t.stopped
    rows.push(row(`testfix-stopped:${s.time}:${s.item}`, 'error', 'tests runner stopped: ' + (s.why || 'see the log'), s.time || ''))
  } else if (t?.state === 'off' && !d.stop && d.testfix?.queue?.count) {
    const n = d.testfix.queue.count
    rows.push(row('testfix-off', 'warning', n + ' failing test' + (n !== 1 ? 's' : '') + ' wait: the tests runner is not running'))
  }
  const w = d.watchdog
  for (const l of w.full ?? []) {                    // a lane out of doctors: red only while it is stopped or stuck
    rows.push(row(`doctors:${l.lane}:${l.free}`, l.down ? 'error' : 'warning',
      `${l.name}: ${l.used} of ${w.doctors_max} doctors used, next free at ${l.free}`))
  }
  if (!w.running && r.running && !d.stop) {          // Stop ends the watchdog first: no alarm
    rows.push(row('watchdog-off', 'warning', 'the watchdog is not running'))
  }
  const seen = new Set<string>()
  const kept = rows.filter((x) => !seen.has(x.key) && !!seen.add(x.key))
  return kept.sort((a, b) => Number(a.tone !== 'error') - Number(b.tone !== 'error') || (b.minutes || 0) - (a.minutes || 0))
}
