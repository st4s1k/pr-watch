// The runners' own lines in queue.log: whose each line is (the feature runner's, the bug runner's "[bugs] ", the tests
// runner's "[testfix] ", the tools runner's "[tools] ", the Rust runner's "[rust] ", the errors loop's "errors: ", the tests job's), why a runner
// stopped, the tests that failed since the last good suite, the inbox files not applied and the usage gate's pause.
import type { FailedTest, GatePause, NotApplied, Stopped } from '../model.ts'
import { hm, plusMinutes, stamp } from './clock.ts'
import { splitLines, type Io } from './io.ts'
import { laneBy } from './lanetable.ts'
import { after } from './text.ts'

export const BUGS = '[bugs] '
export const TOOLS = '[tools] '
export const TESTFIX = '[testfix] '
export const RUST = '[rust] '
const ERRORS = 'errors: '
const STOP = /stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on/
const SETTLED = /ALL CHECKS PASSED|  \w{7} parses|  pushed \w+ to main|  released v|  parked /   // failures before it are past
const NOT_APPLIED = /^(\[bugs\] |\[testfix\] |\[rust\] )?  ((not (queued|dropped)|inbox not applied): .+)$/

// A line of another lane than the one read: the tools, bug or tests runner's or the errors loop's
export const otherLane = (line: string) => [TOOLS, BUGS, TESTFIX, RUST, ERRORS].some((tag) => line.slice(17).startsWith(tag))

// What a "start: " line builds
export const startItem = (line: string) => after(line, 'start: ').split(' (while')[0]!

// The usage gate's note before a runner's pause line has no stamp: it is the lane of the line after it, which this
// gives (null for any other line). Each runner writes its own at each look, one after the other: read as the feature
// runner's, the tools runner's note was its last line (no pause read) and no other runner had its room time
const GATE_NOTE = /^Build (paused|waits for room):/
const noteOf = (log: string[], i: number) => (GATE_NOTE.test(log[i]!) && stamp(log[i + 1] ?? '') ? log[i + 1]! : null)

// The feature runner's lines and the bug runner's: the tests job's, the errors loop's, the tests runner's and the tools
// runner's left out, the bug runner's "[bugs] " taken off, so one reader serves both; each gate note with its runner's lines
export function lanes(log: string[], job: Set<number>) {
  const items: string[] = []
  const bugs: string[] = []
  log.forEach((l, i) => {
    const note = noteOf(log, i)
    const line = note ?? l
    const text = line.slice(17)
    if (job.has(i) || text.startsWith(ERRORS) || text.startsWith(TOOLS) || text.startsWith(TESTFIX) || text.startsWith(RUST)) return
    if (text.startsWith(BUGS) && stamp(line)) bugs.push(note ? l : l.slice(0, 17) + text.slice(BUGS.length))
    else items.push(l)
  })
  return { items, bugs }
}

// The lines of the runner whose queue.log lines start <tag>, the tag taken off; its gate notes kept as they are
export const tagged = (log: string[], tag: string) => log.flatMap((l, i) => {
  const note = noteOf(log, i)
  if (note) return note.slice(17).startsWith(tag) ? [l] : []
  return l.slice(17).startsWith(tag) && stamp(l) ? [l.slice(0, 17) + l.slice(17 + tag.length)] : []
})

// The last words of a session that ended with no result line (its answer file, else its errors)
async function said(io: Io, path: string) {
  for (const name of [path, path + '.err']) {
    const words = splitLines((await io.read(name)) ?? '').map((l) => l.trim()).filter(Boolean)
    if (words.length) return words[words.length - 1]!.slice(0, 200)
  }
  return ''
}

export const lastIndex = <T>(xs: T[], test: (x: T, i: number) => boolean, end = xs.length) => {
  for (let i = Math.min(end, xs.length) - 1; i >= 0; i--) if (test(xs[i]!, i)) return i
  return -1
}

// What the runner stopped on, why, and what its last session said
export async function stopped(io: Io, log: string[]): Promise<Stopped | null> {
  const at = lastIndex(log, (l) => !!stamp(l) && STOP.test(l.slice(16)))
  if (at < 0) return null
  const start = lastIndex(log, (l) => l.includes(' start: '), at)
  const item = start >= 0 ? startItem(log[start]!) : ''
  const between = log.slice(start + 1, at + 1).reverse()
  const stop = between.find((l) => / stopping|no progress on|the queue is empty|stopped \(STOP/.test(l.slice(16)))
  const words = stop?.slice(16).trim()
  const why = words === undefined ? log[at]!.slice(16).trim() : words.includes('stopping: ') ? after(words, 'stopping: ') : words
  let last: string | null = null
  for (const l of log.slice(start + 1).reverse()) {
    const m = /session: no result line \(see (\S+)\)/.exec(l)
    if (m) {
      last = m[1]!
      break
    }
  }
  return { item, why, said: last ? await said(io, last) : '', time: log[at]!.slice(11, 16) }
}

// Each test that failed after the last suite that passed, a push or a park, the latest words kept
export function failing(log: string[]): FailedTest[] {
  const found = new Map<string, string>()
  for (const l of log.slice(lastIndex(log, (x) => SETTLED.test(x)) + 1)) {
    const m = /^\s+(FAIL|ERROR) ([\w.]+): (.*)/.exec(l.slice(16))
    if (stamp(l) && m) found.set(m[2]!, m[3]!.slice(0, 200))
  }
  return [...found].map(([test, error]) => ({ test, error }))
}

// What either runner could not put from its inbox in the queue in the last day, oldest first. An apply that fails again
// says so at each look: only its first line counts, so it is told once
export function notApplied(log: string[], now: Date): NotApplied[] {
  const since = now.getTime() - 24 * 3600000
  const out: NotApplied[] = []
  for (const l of log) {
    const at = stamp(l)
    if (!at || at.getTime() <= since) continue
    const m = NOT_APPLIED.exec(l.slice(17))
    if (!m) continue
    const n = { time: l.slice(0, 16), lane: laneBy('tag', m[1] ?? '')?.env ?? '', text: m[2]! }
    const again = n.text.startsWith('inbox not applied') && out.some((o) => o.text === n.text && o.lane === n.lane)
    if (!again) out.push(n)
  }
  return out
}

// The usage gate's pause: when there is room for the build (or the week's last 12 h start, when that comes first) and
// when the runner looks next. Its note as usage.ts says it, "Build waits for room: ... Room about 02:10", or as it
// said it before ("Build paused: ... On pace again about Thu 14:20")
export function paused(log: string[]): GatePause | null {
  // The pause line need not be the last: the lane holds other lines after it (a release, a groom). The maintainer,
  // 2026-10-20: "Nothing builds or ships now" at 11:56 while the feature runner was paused since 11:25. It ends at a start, a resume,
  // a "goes on", a "gate open" or the Bugs wait's line
  const edge = log.findLastIndex((l) => l.includes('paused by the usage gate') || /^.{17}(start|resume pressed|goes on|gate open|gate changed|waits: \d+ bugs)/.test(l))
  const last = log[edge]
  if (!last || !last.includes('paused by the usage gate')) return null
  const note = log.slice(0, edge).reverse().find((l) => /^Build (paused|waits for room):/.test(l)) || ''
  const at = stamp(last)
  return { until: roomAt(note), next_look: at ? lookAt(last, at) : '' }
}

// What a runner holds for now, "API-4817 waits for the Mac": its newest "  holds: ..." line (runner/ts/macwait.ts), '' when
// "goes on" or a start came after it, or it says none
export function holds(log: string[]): string {
  const last = log.findLast((l) => /^.{17}  (holds|goes on): /.test(l) || /^.{17}start/.test(l))
  return last?.slice(17).startsWith('  holds: ') ? last.slice(17 + '  holds: '.length).replace(/ since \d\d:\d\d$/, '') : ''
}

// The time a gate note names ("11:31", "Thu 14:20"), '' when it names none; the runners read it too (runner/ts/pass.ts)
export const roomAt = (note: string) => /(?:Room about|On pace again about|No pause from) ((?:\w+ )?\d\d:\d\d)/.exec(note)?.[1] ?? ''

// When the runner looks next: its own "looking again about 11:32" (pass.ts gateWait), else its stamp + 30 min. The
// maintainer, 2026-10-20: "room about 11:31" shown at 11:51 while paused, as the runner slept its 30 min
const lookAt = (line: string, at: Date) => /looking again about (\d\d:\d\d)/.exec(line)?.[1] ?? hm(plusMinutes(at, 30))
