// What each runner used of the week so far, by its own sessions (the maintainer, 2026-10-10: "I want token
// consumption percentages on all 3 runners"). Each runner session of the week (sessions/<time>-<label>.txt, its id in
// .sid), its transcript and its agents' logs in usage.ts's units (cost.ts), the replies from the week's start on
// (weekstart.ts), summed by runner (sessionlane.ts): usage/buildcost.mjs's way, never queue.log's "M units since" (that
// counts every session on the Mac at once). A session is kept by its id (one that goes on in the same session counts
// once) in state/.progress-shares.json, its logs' places while it runs: a read reads on only what grew, and a session
// that ended keeps only its sums and is not read again, so a read costs no more as the week grows. A session read for
// the first time takes a few log parts a read (PARTS); the shares wait until every session was read to its end once.
// A new week starts the file again; a reset that moved by seconds does not. Which sessions are the runners' is one
// rule with usage/builds.ts (the builds' own use, for the gate's budget): an id in sessions/*.txt.sid named from 12 h
// before the week on, its agents' logs beside its transcript; a change to it changes both.
import type { Shares } from '../model.ts'
import { resultOf } from './buildcosts.ts'
import { fileStamp, midnight } from './clock.ts'
import { readOn, type Kept } from './cost.ts'
import { asRecord, readJson, replace, splitLines, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { ps } from './procs.ts'
import { labelOf, laneOf, type ShareLane } from './sessionlane.ts'
import { logsOf, withAgents } from './transcript.ts'
import { sameReset, weekStart } from './weekstart.ts'

const PARTS = 6                                     // first reads in one read: log parts (up to 4 MiB) or transcripts looked for
const BEFORE_MS = 12 * 3600 * 1000                  // a session started up to 12 h before the week may reply in it
const ENDED_MS = 12 * 3600 * 1000                   // no result 12 h on and nothing running: cut short or gone
const WEEK_MS = 7 * 24 * 3600 * 1000

type Session = {
  lane: ShareLane; label: string; result: string; units: number; week: number
  seen?: boolean                                    // read to its end once
  done?: boolean                                    // ended and read to its end: not read again
  main?: string                                     // its transcript, once found
  logs: Record<string, Kept>                        // while it runs
}
type Store = { start: number; names: Record<string, string[]>; sids: Record<string, Session> }

// A build that answered READY: its runner, its result line and what it cost on its own, M units (owncost.ts)
export type Answered = { lane: ShareLane; result: string; units: number }

const sum = (kept: Kept[], pick: (k: Kept) => number) => kept.reduce((n, k) => n + pick(k), 0)

// Reads on each log of session <sid> while parts are left; whether nothing is left to read now
async function readSession(io: Io, sid: string, s: Session, since: number, left: { parts: number }) {
  if (!s.main && left.parts-- <= 0) return false
  const logs = s.main ? await withAgents(io, s.main) : await logsOf(io, sid, '')
  if (!logs.length) return true                     // no transcript (yet): nothing to read
  s.main = logs[0]
  let caught = true
  for (const path of logs) {
    let kept: Kept = s.logs[path] ?? { at: 0, units: 0, keys: [] }
    for (let size = (await io.stat(path))?.size ?? 0; kept.at !== size;) {
      if (left.parts-- <= 0) {
        caught = false
        break
      }
      const next = await readOn(io, path, kept, since)
      if (next.at === kept.at && next.units === kept.units) break   // a line still being written: the next read takes it
      kept = next
      size = (await io.stat(path))?.size ?? 0
    }
    s.logs[path] = kept
  }
  s.units = sum(Object.values(s.logs), (k) => k.units)
  s.week = sum(Object.values(s.logs), (k) => k.week ?? 0)
  return caught
}

// A session that ended: its result line ("" for none), when none of its answers runs (a .pid whose process is alive)
// and the newest says its result or is 12 h old; null while it runs
async function ended(io: Io, f: Files, names: string[], alive: Set<string>) {
  for (const n of names) if (alive.has(((await io.read(f.answers + '/' + n + '.pid')) ?? '').trim())) return null
  const newest = f.answers + '/' + names[names.length - 1]
  const result = resultOf((await io.read(newest)) ?? '')
  if (result) return result
  const at = (await io.stat(newest)) ?? (await io.stat(newest + '.sid'))
  return !at || io.now.getTime() - at.mtimeMs > ENDED_MS ? '' : null
}

// The store, as kept for this week's start (give or take its seconds); a new one for a new week
async function storeOf(io: Io, file: string, start: number): Promise<Store> {
  const was = asRecord(await readJson(io, file))
  return typeof was.start === 'number' && sameReset(was.start, start)
    ? { start: was.start, names: asRecord(was.names) as Store['names'], sids: asRecord(was.sids) as Store['sids'] }
    : { start, names: {}, sids: {} }
}

// Each new answer file's sessions, with the runner they belong to; a session that ended and goes on is read again
async function addNames(io: Io, f: Files, store: Store, names: string[]) {
  for (const n of Object.keys(store.names)) if (!names.includes(n)) delete store.names[n]
  for (const name of names) {
    if (store.names[name]) continue
    const sids = [...new Set(splitLines((await io.read(f.answers + '/' + name + '.sid')) ?? '').map((l) => l.trim()).filter(Boolean))]
    if (!sids.length) continue                      // not written yet: the next read
    store.names[name] = sids
    for (const sid of sids) {
      const s = store.sids[sid]
      if (s?.done) Object.assign(s, { done: false, seen: false, logs: {} })   // from its start: it kept no places
      else if (!s) store.sids[sid] = { lane: laneOf(name, (await io.read(f.answers + '/' + name + '.how')) ?? ''), label: labelOf(name),
        result: '', units: 0, week: 0, logs: {} }
    }
  }
  const named = new Set(Object.values(store.names).flat())
  for (const sid of Object.keys(store.sids)) if (!named.has(sid)) delete store.sids[sid]
}

// Each runner's units of the week (null until every session was read once, or with no calibration: no week), and the
// builds that answered READY (the last 7 days with no calibration)
export async function shares(io: Io, f: Files): Promise<{ shares: Shares | null; answered: Answered[] }> {
  const week = await weekStart(io, f)
  const file = f.at('.progress-shares.json')
  const store = await storeOf(io, file, (week ?? midnight(new Date(io.now.getTime() - WEEK_MS))).getTime())
  const before = JSON.stringify(store)
  const from = fileStamp(new Date(store.start - BEFORE_MS))
  const names = (await io.list(f.answers)).map((e) => e.name)
    .filter((n) => n.endsWith('.txt.sid') && !n.startsWith('.')).map((n) => n.slice(0, -4)).filter((n) => n >= from).sort((a, b) => Number(a > b) - Number(a < b))
  await addNames(io, f, store, names)
  const alive = new Set((await ps(io)).map((p) => p.pid))
  const left = { parts: PARTS }
  for (const [sid, s] of Object.entries(store.sids).reverse()) {   // the newest first
    if (s.done) continue
    if (!(await readSession(io, sid, s, store.start, s.seen ? { parts: Infinity } : left))) continue   // one read before: what grew
    s.seen = true
    const result = await ended(io, f, names.filter((n) => store.names[n]?.includes(sid)), alive)
    if (result === null) continue
    Object.assign(s, { done: true, result, logs: {} })
  }
  const text = JSON.stringify(store)
  if (text !== before) await replace(io, file, text)
  const all = Object.values(store.sids)
  const lane = (l: ShareLane) => all.filter((s) => s.lane === l).reduce((n, s) => n + s.week, 0) / 1e6
  return {
    shares: week && all.every((s) => s.seen) ? { runner: lane('runner'), bugs: lane('bugs'), testfix: lane('testfix'), tools: lane('tools'), rust: lane('rust'),
      others: lane('others') } : null,
    answered: all.filter((s) => s.label === 'build' && s.result.startsWith('READY ')).map((s) => ({ lane: s.lane, result: s.result, units: s.units / 1e6 })),
  }
}
