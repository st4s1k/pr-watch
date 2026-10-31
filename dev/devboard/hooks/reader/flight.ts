// The item furthest along, as four stages (Build, Check, Push, Release: ../stages.ts), each waits, running, done or failed, with its
// number, its words and its weight on the journey bar; and the build after it (running, built or held). The check is
// that the item's scripts parse, cargo and the changed files' tests pass, and test_docs when it changed the docs; the full
// suite runs in the tests job, on each release.
import type { Building, Flight, Rerun, Releasing, Ship, Stage, Testing } from '../model.ts'
import { buildSpan } from './buildspan.ts'
import { hm, plusMinutes, round, secondsBetween } from './clock.ts'
import { stepsBy } from './hang.ts'
import type { Io } from './io.ts'
import { partInFlight } from './parts.ts'
import { CHECKED, medians, nextVersion, PUSHED, sizeKind } from './shipping.ts'
import type { Note } from './sleep.ts'
import { markStuck, stuckStage } from './stuckstage.ts'
import { plain } from './text.ts'
import { BUILD_STAGES, waiting } from '../stages.ts'

const stage = (key: string) => BUILD_STAGES.find((s) => s.key === key)!   // a stage's words, by its key
const BUILD = stage('build')
const CHECK = stage('check')
const PUSH = stage('push')
const RELEASE = stage('release')

export type FlightInput = {
  testing: Testing | null; building: Building | null; ship: Ship | null; rerunning: Rerun | null; releasing: Releasing | null
  waiting: string | null; runner: { running: boolean; stopping?: boolean }; queue?: { next?: { title: string }[] } | null
  sessions?: { runner: { label: string; lane?: string; steps?: string[] }[] } | null; lane?: string; folder?: string
  build_minutes?: number
  held?: boolean; watched?: boolean                 // the Claude sessions are held (a pause); the watchdog runs
  gaveUp?: boolean; theirLock?: boolean             // it gave up on a stuck stage here; the other runner holds the ship lock
  asleep?: Note[]                                   // the Mac's sleep, as the watchdog noted it (reader/sleep.ts)
}

// A Check that passed, in words, by its last line: the scripts parse, and test_docs passed when the docs changed
const checkedWords = (line: string) => (line.includes('passes test_docs') ? 'scripts parse, docs pass'
  : line.includes('parses') ? 'scripts parse' : CHECK.done)

// This lane's runner sessions (the feature runner's lane is '')
const ownSessions = (d: FlightInput) => (d.sessions?.runner || []).filter((r) => (r.lane || '') === (d.lane || ''))

// What a running Check says of its step
const STEP_WORDS: Record<string, string> = { scripts: 'scripts being parsed', cargo: 'cargo runs', tests: "the changed files' tests run" }

// The Check stage of an item handed to its check: that its scripts parse, and test_docs (seconds); an item checked
// before 2026-10-06 shows its full suite, as it ran then
function checkStage(t: Testing | null, rerun: Rerun | null, s: Ship | null, fixing: boolean, now: Date): Stage {
  if (t) {
    const exp = round((t.expected || 35 * 60) / 60)
    const failed = t.failed.length
    return { name: 'Check', state: 'running', value: String(t.minutes), unit: 'of ~' + exp + ' min',
      fraction: exp ? Math.min(0.95, t.seconds / (exp * 60)) : 0, failed,
      detail: 'the full suite' + (t.ends ? ' · ends ' + t.ends : '') + (failed ? ' · ' + failed + ' failed' : ''), weight: Math.max(exp, t.minutes) }
  }
  if (rerun) {
    return { name: 'Check', state: 'running', value: String(rerun.minutes), unit: 'min', fraction: 0.5,
      detail: 'rerunning ' + rerun.what + ' alone', weight: 35 }
  }
  if (s?.check === 'running') {                    // its ship runs: its check goes on
    const secs = s.running_secs || 0
    return { name: 'Check', state: 'running', value: String(Math.floor(secs / 60)), unit: 'min', fraction: 0.5,
      step: s.step, detail: (STEP_WORDS[s.step ?? ''] ?? 'checking') + ' · since ' + hm(new Date(now.getTime() - secs * 1000)), weight: 1 }
  }
  const line = s?.checked || ''
  const suite = /suite \w{7}: ALL CHECKS PASSED.*· (\d+) min$/.exec(line)
  if (s?.check === 'done') {
    if (suite) return { name: 'Check', state: 'done', value: suite[1]!, unit: 'min', detail: 'suite passed ' + s.checked_at, weight: Number(suite[1]) }
    return { name: 'Check', state: 'done', value: s.checked_at || '✓', unit: '', detail: checkedWords(line), weight: 1 }
  }
  const bad = /does not parse: ?(.*)/.exec(line)
  const what = bad ? 'does not parse: ' + bad[1]!.split(/\s+/).filter(Boolean).map((f) => f.split('/').pop()).join(' ')
    : line.includes('fails test_docs') ? 'fails test_docs' : 'failed'
  return { name: 'Check', state: 'failed', value: '✕', unit: '', detail: what + (fixing ? ' · a fix session works on it' : ''), weight: 1 }
}

const PUSH_WORDS: Record<string, string> = { waits: PUSH.waits, running: 'GitHub not reachable · retrying', done: PUSH.done, failed: 'main moved: by hand' }

// The stages of an item handed to its check, and what it is
async function shipped(io: Io, log: string[], d: FlightInput, push: number, release: number) {
  const { testing: t, ship: s, rerunning: rerun, releasing: rel } = d
  const now = io.now
  const sha = (t || s)!.commit.slice(0, 7)
  let at = -1
  log.forEach((l, i) => { if (CHECKED.test(l) && l.includes(sha)) at = i })
  if (at < 0) at = log.length - 1
  const span = await buildSpan(io, log, sha, at, (t || s)!.title)   // its own build's, never an older one's
  const item = span.item ?? (s || t)!.title
  const { from, to } = span
  const built = from && to ? round(secondsBetween(from, to) / 60) : null
  const stages: Stage[] = [{ name: 'Build', state: 'done', value: built !== null ? String(built) : '✓', unit: built !== null ? 'min' : '',
    detail: (from && to ? hm(from) + ' – ' + hm(to) + ' · ' : '') + BUILD.done, weight: built || d.build_minutes || BUILD.weight }]
  const fixing = ownSessions(d).some((r) => r.label === 'fix')
  stages.push(checkStage(t, rerun, s, fixing, now))
  const [kind, version] = await nextVersion(io, sha)
  const p = s?.push || 'waits'
  const r = s?.release || 'waits'
  const pushedLine = p === 'done' ? [...log].reverse().find((l) => PUSHED.test(l)) || '' : ''
  stages.push({ name: 'Push', state: p, value: pushedLine ? pushedLine.slice(11, 16) : '–', unit: '', detail: PUSH_WORDS[p]!, weight: push })
  if (r === 'running' && rel) {
    stages.push({ name: 'Release', state: 'running', value: String(rel.minutes), unit: 'of ~' + release + ' min',
      fraction: Math.min(0.95, rel.seconds / (release * 60)), detail: rel.version + ' · being cut', weight: Math.max(release, rel.minutes), step: rel.version })
  } else {
    const words: Record<string, string> = { waits: version ? 'next ' + kind + ', ' + version : RELEASE.waits, running: 'being cut',
      done: RELEASE.done, failed: 'see the release log' }
    const nothing = s?.nothing ? 'nothing to release' + (s.shipped_in ? ' · already shipped in ' + s.shipped_in : '') : ''
    stages.push({ name: 'Release', state: r, value: s?.version || '–', unit: '', detail: nothing || (s?.later ? 'with the next release' : words[r]!), weight: release })
  }
  let eta = ''
  if (r === 'running' && rel) eta = hm(plusMinutes(now, Math.max(0, release - rel.minutes)))
  else if (r === 'waits' && !s?.later && t && t.ends) {
    const [h, m] = t.ends.split(':').map(Number) as [number, number]
    eta = hm(plusMinutes(new Date(now.getFullYear(), now.getMonth(), now.getDate(), h, m), push + release))
  } else if (r === 'waits' && !s?.later && stages[1]!.state === 'done') eta = hm(plusMinutes(now, (p !== 'done' ? push : 0) + release))
  // its build's own cost comes after the read (owncost.ts): queue.log's "M units since" counts every session at once
  return { item: plain(item), commit: sha, units: null, release_eta: eta, stages,
    ...(s?.pushed ? { pushed: s.pushed } : {}) }
}

// The stages of an item being built, nothing in flight before it
function building(b: Building, now: Date, push: number, release: number) {
  if (b.stage === 'plan') {                        // its plan session: no expected time, a plan's length is not a build's
    const since = hm(new Date(now.getTime() - b.seconds * 1000))
    const stages: Stage[] = [
      { name: 'Build', state: 'running', value: String(b.minutes), unit: 'min', fraction: 0.5, detail: 'planning · since ' + since, weight: 30 },
      waiting(CHECK), waiting(PUSH, push), waiting(RELEASE, release),
    ]
    return { item: plain(b.item), commit: '', units: b.cost ?? null, release_eta: '', stages }
  }
  const exp = b.expected || 30
  const stages: Stage[] = [
    { name: 'Build', state: 'running', value: String(b.minutes), unit: 'of ~' + exp + ' min', fraction: Math.min(0.95, b.seconds / (exp * 60)),
      detail: 'ready ~' + hm(plusMinutes(now, Math.max(0, exp - b.minutes))), weight: Math.max(exp, b.minutes) },
    waiting(CHECK), waiting(PUSH, push), waiting(RELEASE, release),
  ]
  const eta = hm(plusMinutes(now, Math.max(0, exp - b.minutes) + push + release))
  return { item: plain(b.item), commit: '', units: b.cost ?? null, release_eta: eta, stages }
}

// The commit of an item built and waiting to ship, from its READY line
const readySha = (log: string[], item: string) =>
  [...log].reverse().find((l) => l.includes('build session: READY ') && l.includes(item))?.split('READY ')[1]!.split(' ')[0]

// Two shas of one commit, one maybe short (abc1234 and abc1234def)
const sameCommit = (a?: string | null, b?: string | null) => !!a && !!b && (a.startsWith(b) || b.startsWith(a))

// The item furthest along and the build after it; null when nothing is in flight. <log>: the items' lines only
export async function flight(io: Io, log: string[], d: FlightInput): Promise<Flight | null> {
  const { testing: t, building: b, ship: s, rerunning: rerun } = d
  const { push, release } = medians(log)
  const isShipping = !!((t || s) && (t || rerun || (s && !s.parked && !(s.check === 'done' && s.push === 'done' && s.release === 'done' && !s.nothing))))
  if (!isShipping && !b) return null
  const subject = isShipping ? await shipped(io, log, d, push, release) : building(b!, io.now, push, release)
  const steps = stepsBy(ownSessions(d).map((r) => ({ label: r.label, steps: r.steps || [] })), io.now)   // signs of life
  const stuck = stuckStage(log, isShipping ? s : null, isShipping ? null : b, io.now, !!d.held, !!d.theirLock, steps,
    d.asleep)
  if (stuck) markStuck(subject.stages, stuck, d.watched === false ? 'off' : d.gaveUp ? 'gaveUp' : 'on')
  const folder = d.folder || 'pr-watch-dev'
  const [size, kind] = await sizeKind(io, subject.item, folder)
  const said = isShipping ? { subject: (s || t)!.title, sha: subject.commit } : {}   // a part says which (reader/parts.ts)
  const item = await partInFlight(io, subject.item, said)
  let next: Flight['next'] = null
  if (isShipping && b) {
    next = { state: 'building', item: await partInFlight(io, plain(b.item), {}), minutes: b.minutes, expected: b.expected ?? null }
  } else if (isShipping && d.waiting && !sameCommit(readySha(log, d.waiting), subject.commit)) {   // not the one shipping
    const sha = readySha(log, d.waiting)
    next = { state: 'built', item: sha ? await partInFlight(io, plain(d.waiting), { sha }) : plain(d.waiting) }
  } else if (d.runner.stopping || !d.runner.running) {
    const queued = d.queue?.next || []
    if (queued.length) next = { state: 'held', item: await partInFlight(io, queued[0]!.title, {}) }
  }
  return { ...subject, item, size, kind, stages: subject.stages, next }
}
