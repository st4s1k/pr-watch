// The installed PR Watch's new error records, for the runner's errors loop to triage (run-queue.sh errors; the
// maintainer, 2026-10-06: "why isn't it auto handled by the main job ... orchestrator"), and what became of each, for
// the dev board's Errors card (errorstore.ts, state/errors.json).
//
//   run-queue.sh errorwatch --take        the records to triage now, as JSON, marked told and kept, each with the PR
//                                         Watch version it happened on (its "version" field, else ""); [] when none yet
//   ... --outcome ID KIND TEXT            the triage's word on one: KIND bug, already, network, known or other; for bug
//                                         and already TEXT is the item's exact bold title
//   ... --back ID ITEM VERSION COMMIT FIX one that came back after its fix shipped: when it happened on VERSION (the
//                                         fix's) or later, ITEM opens with the fix (FIX, its title; COMMIT, its commit),
//                                         is queued (queue-add --force error-ID) and kind back is recorded; else it
//                                         says "not back" and changes nothing
//   ... --settle ID…                      after a triage that ended READY: those with an outcome acknowledged in PR Watch
//                                         (as --ack), those without given back (as --untake); prints the batch in words
//   ... --lines ID…                       after the settle: the dev chat's line for each of those with an outcome and not
//                                         told yet (Error: <source>: <what>. Queued: ...), marked told; one line each
//   ... --ack ID…                         acknowledged in PR Watch's own Errors; prints how many, 0 while it has no command
//   ... --untake [ID…]                    given back: they come again in the next batch; no ID: every one taken and not
//                                         settled (a loop stopped mid-batch)
//   ... --list                            every record kept, newest first, with where it is now, as JSON
//   ... --clear ID                        that record's finished entries out of the store; prints how many
//   ... --clear-done                      every finished entry out of the store; prints how many
//   ... --clear-shown ID…                 the board's × and Clear done: those records' decided entries out of the store,
//                                         as the board saw them finished (it also follows fixes landed from the cloud or
//                                         by hand, devboard reader/landed.ts, which this store cannot see); prints how many
//
// The runner depends on PR Watch, never the other way (the maintainer: "it's important that PR Watch doesn't depend on
// devboard, devboard is for development only"): it uses PR Watch's public command, `prw errors --json` and
// `prw errors-ack`; PR Watch knows nothing of the runner. Pure: the world comes in as an ErrorWatchWorld, the real one in tools/errorwatch.mjs.
import { iso, isoSeconds, secondsBetween } from '../../devboard/hooks/reader/clock.ts'
import { holds, opened, opening } from './cameback.ts'
import { clear, clearShown, decide, devLine, gone, giveBack, KINDS, listing, newest, pending, remember, type Entry, type Rec }
  from './errorstore.ts'
import { pyJson, pyRepr, pyStr, words } from './pyform.ts'
import { blockOf, cut, title } from './queuefile.ts'

export const USAGE = "errorwatch: the installed PR Watch's new error records, for the runner's errors loop to triage " +
  '(run-queue.sh'
export const EVERY = 600                            // s: at most one batch per 10 min
const SEVERE = ['warning', 'error', 'critical']
const WORDS: Record<string, string> = { bug: 'bug queued', already: 'already queued', back: 'came back', network: 'network',
  known: 'known', other: 'other' }

export type Told = { told: Record<string, unknown>; sent: string | null }

export type ErrorWatchWorld = {
  now: Date
  ctl(args: string[]): { code: number; out: string }   // PR Watch's command: (2, '') when it cannot run
  told(): Told | null                               // state/.errors-told.json, null when none or no JSON
  saveTold(told: Told): void
  store(): Entry[]                                  // state/errors.json
  saveStore(entries: Entry[]): void
  health(): unknown                                 // state/health.json, undefined when none or no JSON
  readFailed(why: string | null): void              // state/errors-read.json: why PR Watch's errors cannot be read, null when they can
  read(path: string): string                        // an item's text (throws when it cannot)
  write(path: string, text: string): void
  queueAdd(name: string, item: string): { code: number; said: string }   // queue-add --force: what it said
  log(): string[]                                   // queue.log's lines
  runnerErrors(): Rec[] | null                      // the runners' own red errors now (runnererrors.ts); null when the board cannot be read
  print(line: string): void
  fail(line: string): void                          // on stderr: the run fails (exit 1)
}

// PR Watch's error records (the "errors" list of `prw errors --json`): the list, or why it cannot be read
export function look(w: ErrorWatchWorld): { list: Rec[] } | { why: string } {
  const { code, out } = w.ctl(['errors', '--json'])
  if (code !== 0) return { why: code === 2 && !out ? 'prw did not run' : `prw errors exited ${code}` }
  let found: unknown
  try {
    found = JSON.parse(out)
  } catch {
    return { why: 'prw errors printed no JSON' }
  }
  const list = (found as { errors?: unknown } | null)?.errors
  if (!Array.isArray(list)) return { why: 'prw errors gave no "errors" list' }
  return { list: list.filter((r) => r && typeof r === 'object' && !Array.isArray(r)) }
}

// PR Watch's error records; null when it cannot say
export const records = (w: ErrorWatchWorld): Rec[] | null => {
  const read = look(w)
  return 'list' in read ? read.list : null
}

// Python's: failingSince or firstSeen. A runner's own error is the same one while its key is (its time is only HH:MM:
// a stop that lasts into the next day is no new failure)
const failing = (r: Rec) => (r.lane === 'tools' ? r.firstSeen : r.failingSince || r.firstSeen) ?? null

export function isOpen(r: Rec) {
  const since = String(failing(r) || '')
  const recovered = String(r.recoveredAt || '')
  return SEVERE.includes(r.severity as string) && !r.acknowledged && (!recovered || recovered < since)
}

// The health check green, or too old to hold for, or none (no health loop: nothing to hold for)
export function green(h: unknown, now: Date) {
  if (!h || typeof h !== 'object') return true
  const health = h as Rec
  if (!('at' in health)) return true
  const at = iso(health.at)
  if (at === null) return true
  const fresh = secondsBetween(at, now) < 300
  return ('green' in health ? health.green : true) || !fresh
}

const SHOWN = ['id', 'severity', 'source', 'message', 'detail', 'fixHint', 'link', 'firstSeen', 'failingSince', 'count']
const shown = (r: Rec): Rec => ({
  ...Object.fromEntries(SHOWN.map((k) => [k, r[k] === undefined || r[k] === null ? null : cut(pyStr(r[k]), 600)])),
  ...(r.lane ? { lane: r.lane } : {}),              // a runner's own error says its lane
})

export function take(w: ErrorWatchWorld): Rec[] {
  const state = w.told()
  const read = look(w)
  const app = 'list' in read ? read.list : null
  w.readFailed('why' in read ? read.why : null)
  if (app === null) return []                       // cannot read PR Watch's errors: no triage for it (the board says why)
  const kept = w.store()
  const board = w.runnerErrors()
  const found = [...app, ...(board ?? [])].filter((r) => r.id)
  if (board !== null && gone(kept, new Set(found.filter(isOpen).map((r) => r.id)), w.now)) w.saveStore(kept)   // given
                                                    // back, then closed meanwhile (in PR Watch, or off the board): settled
  if (state === null) {                             // the first run: what is there is known, nothing is said
    w.saveTold({ told: Object.fromEntries(found.map((r) => [r.id, failing(r)])), sent: null })
    return []
  }
  if (board !== null) {                             // a runner error off the board is forgotten: it is news if it comes again
    const open = new Set(board.map((r) => r.id))
    const old = Object.keys(state.told).filter((i) => i.startsWith('runner-') && !open.has(i))
    for (const i of old) delete state.told[i]
    if (old.length) w.saveTold(state)
  }
  if (!green(w.health(), w.now)) return []
  const fresh = found.filter((r) => isOpen(r) && (state.told[r.id as string] ?? null) !== failing(r))
  const sent = state.sent ? iso(state.sent) : null
  if (!fresh.length || (sent && secondsBetween(sent, w.now) < EVERY)) return []
  for (const r of fresh) state.told[r.id as string] = failing(r)
  state.sent = isoSeconds(w.now)
  w.saveTold(state)
  const taken = fresh.map((r) => ({ ...shown(r), version: r.version ? String(r.version) : null }))   // its release, when PR Watch writes it
  remember(kept, taken, w.now)
  w.saveStore(kept)
  return taken
}

// Acknowledged through PR Watch's own command: how many (a record that fails again later is no longer acknowledged
// there, and is taken again here)
export function ack(w: ErrorWatchWorld, ids: string[]) {
  const { code, out } = w.ctl(['errors-ack', ...ids])
  return code === 0 && /^[0-9]+$/.test(out.trim()) ? Number(out.trim()) : 0
}

export function untake(w: ErrorWatchWorld, given: string[]) {
  const kept = w.store()
  const ids = given.length ? given : pending(kept)
  const state = w.told()
  if (state) {
    for (const i of ids) delete state.told[i]
    state.sent = null
    w.saveTold(state)
  }
  giveBack(kept, ids, w.now)
  w.saveStore(kept)
}

export function outcome(w: ErrorWatchWorld, i: string, kind: string, text: string) {
  if (!KINDS.includes(kind) || kind === 'back') {
    const kinds = KINDS.filter((k) => k !== 'back').join(', ')
    return w.fail(`errorwatch --outcome: the kind is one of ${kinds}, not ${pyRepr(kind)} (one that came back: --back)`)
  }
  const kept = w.store()
  if (!decide(kept, i, kind, cut(words(text), 300), w.now)) return w.fail(`errorwatch --outcome: no record ${i} was taken`)
  w.saveStore(kept)
}

// Record <i> came back after the fix that shipped in <fix>: the item opens with that fix, is queued, and kind back is
// recorded with the item's title. Not on <fix> or later (or no version known): "not back", nothing changed
export function back(w: ErrorWatchWorld, i: string, item: string, fix: string, commit: string, fixTitle: string) {
  const kept = w.store()
  const e = newest(kept, i)
  if (e === undefined) return w.fail(`errorwatch --back: no record ${i} was taken`)
  if (!holds(e.version, fix)) {
    const on = e.version ? `on ${e.version}` : 'on a version nothing tells'
    return w.fail(`not back: record ${i} happened ${on}, not on ${fix} or later; record it already or known`)
  }
  const text = opened(w.read(item), opening(fixTitle, fix, commit))
  w.write(item, text)
  const { code, said } = w.queueAdd(`error-${i}`, item)
  if (code) return w.fail(`errorwatch --back: not queued: ${said}`)
  const named = cut(words(title(blockOf(text.trim()))), 300)   // as --outcome keeps it
  decide(kept, i, 'back', named, w.now, { fix: words(fixTitle), fixedIn: fix, commit })
  w.saveStore(kept)
  w.print(said)
}

// After READY: what has an outcome acknowledged in PR Watch, what has none given back; the batch in words
export function settle(w: ErrorWatchWorld, ids: string[]) {
  const kept = w.store()
  const decided = new Map(ids.map((i) => [i, (newest(kept, i)?.outcome ?? null) as Rec | null]))
  const done = ids.filter((i) => decided.get(i))
  const left = ids.filter((i) => !decided.get(i))
  const app = done.filter((i) => !i.startsWith('runner-'))   // a runner's own error is not in PR Watch
  if (app.length) ack(w, app)
  if (left.length) untake(w, left)
  const counts = new Map<string, number>()
  for (const i of done) {
    const kind = String(decided.get(i)!.kind)
    counts.set(kind, (counts.get(kind) ?? 0) + 1)
  }
  const said = [...counts].map(([k, n]) => `${n} ${WORDS[k] ?? k}`)
  if (left.length) said.push(`${left.length} with no outcome: again in the next batch`)
  return said.join(', ') || 'nothing to settle'
}

// The dev chat's lines for those records the triage decided, each once (marked told, saved)
export function lines(w: ErrorWatchWorld, ids: string[]) {
  const kept = w.store()
  const out: string[] = []
  for (const i of ids) {
    const e = newest(kept, i)
    if (!e?.outcome || e.toldDev) continue
    out.push(devLine(e))
    e.toldDev = isoSeconds(w.now)
  }
  if (out.length) w.saveStore(kept)
  return out
}

// One call, as its command line says it
export function errorwatch(w: ErrorWatchWorld, argv: string[]) {
  const [cmd = '', ...args] = argv
  if (cmd === '--take') w.print(pyJson(take(w)))
  else if (cmd === '--outcome' && args.length >= 3) outcome(w, args[0]!, args[1]!, args.slice(2).join(' '))
  else if (cmd === '--back' && args.length >= 5) back(w, args[0]!, args[1]!, args[2]!, args[3]!, args.slice(4).join(' '))
  else if (cmd === '--settle') w.print(settle(w, args))
  else if (cmd === '--lines') for (const l of lines(w, args)) w.print(l)
  else if (cmd === '--ack') w.print(String(args.length ? ack(w, args) : 0))
  else if (cmd === '--untake') untake(w, args)
  else if (cmd === '--list') w.print(pyJson(listing(w.store(), w.log())))
  else if (cmd === '--clear-shown') {
    const kept = w.store()
    const n = clearShown(kept, args)
    w.saveStore(kept)
    w.print(String(n))
  } else if (cmd === '--clear-done' || (cmd === '--clear' && args.length)) {
    const kept = w.store()
    const n = clear(kept, w.log(), cmd === '--clear' ? args[0]! : null)
    w.saveStore(kept)
    w.print(String(n))
  } else w.fail(USAGE)
}
