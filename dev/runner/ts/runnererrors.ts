// The runners' own red errors as error records, for the errors loop to triage like PR Watch's (the maintainer,
// 2026-10-26: "Errors, sorted, and I'm told"): a stop of either runner, an inbox file not applied, a Stuck row. They
// were red Notifications that nothing sorted and the dev chat never heard. Each is a record of the tools lane, whose id
// holds the same key the old notification had: the same error is one record, however often it is read. Pure.
import { calm } from '../../devboard/hooks/finished.ts'
import type { BoardData, Stopped } from '../../devboard/hooks/model.ts'
import type { Rec } from './errorstore.ts'

const LANES: Record<string, string> = { '': 'Runner', bugs: 'Bug runner', testfix: 'Tests runner', refactor: 'Refactor runner' }   // an inbox's runner
const OWN = /^(stopped|bugs-stopped|failed):/           // the stops are told by their runner, a failed test is a test result
const hex = (n: number) => (n >>> 0).toString(16).padStart(8, '0')
// Twelve hex digits of the text: two 32-bit FNV-1a runs from different starts (no node types in the type check)
function hash(text: string) {
  let [a, b] = [0x811c9dc5, 0x01000193]
  for (let i = 0; i < text.length; i++) {
    a = Math.imul(a ^ text.charCodeAt(i), 0x01000193)
    b = Math.imul(b ^ text.charCodeAt(i), 0x811c9dc5 | 1)
  }
  return (hex(a) + hex(b)).slice(0, 12)
}
const pad = (n: number) => String(n).padStart(2, '0')

// "09:15" as today's date, or yesterday's when it is later than now; "2026-10-26 11:05" as ISO; null when neither
function since(time: string | undefined, now: Date): string | null {
  const day = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
  const clock = /^(\d\d):(\d\d)$/.exec(time ?? '')
  if (clock) {
    if (time! <= `${pad(now.getHours())}:${pad(now.getMinutes())}`) return `${day}T${time}:00`
    const before = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)
    return `${before.getFullYear()}-${pad(before.getMonth() + 1)}-${pad(before.getDate())}T${time}:00`
  }
  const full = /^(\d{4}-\d\d-\d\d) (\d\d:\d\d)$/.exec(time ?? '')
  return full ? `${full[1]}T${full[2]}:00` : null
}

function record(key: string, severity: string, source: string, message: string, failingSince: string | null): Rec {
  const id = 'runner-' + hash(key)
  return { id, severity, source, message, detail: null, link: null, failingSince, firstSeen: key, count: 1, lane: 'tools' }
}

// The runner errors on the board now, in the board's order
export function runnerErrors(d: BoardData, now: Date): Rec[] {
  const out: Rec[] = []
  const stop = (running: boolean | undefined, s: Stopped | null | undefined, tag: string, source: string) => {
    if (running || !s || calm(s)) return
    out.push(record(tag + ':' + s.time + ':' + (s.item || ''), 'error', source, 'stopped: ' + (s.why || 'no reason given'), since(s.time, now)))
  }
  stop(d.runner?.running, d.runner?.stopped, 'stopped', 'Runner')
  stop(d.bugs?.runner?.running, d.bugs?.runner?.stopped, 'bugs-stopped', 'Bug runner')
  for (const n of d.not_applied || []) {
    out.push(record('not-queued:' + n.time + ':' + n.text, 'error', LANES[n.lane] ?? 'Runner', n.text, since(n.time, now)))
  }
  for (const x of d.stuck || []) {                  // a lane out of doctors only when it is down: amber is no alarm
    if (OWN.test(x.key) || (x.key.startsWith('doctors:') && x.tone !== 'error')) continue
    out.push(record('stuck:' + x.key, x.tone === 'error' ? 'error' : 'warning', 'Stuck', x.what, since(x.since, now)))
  }
  return out
}
