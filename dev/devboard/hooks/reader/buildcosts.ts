// What each build that finished cost on its own, with its item's size and kind: what a queued item is expected to
// cost (expected.ts). The three runners' build sessions (sessions/<time>-build.txt, the lane on its .how's second
// line), each one's transcript and its agents' logs in usage.ts's units: usage/buildcost.mjs's way, the same figure
// queue.log prints per session (run-queue.sh usage --session). The size and kind from WORK.md or work.md as the
// build found it (git history). A build is read once, when its answer says READY, and kept in state/.build-costs.json
// with the newest KEPT; a long log takes a few reads, so a read takes at most NEW of them. How long each took: from its
// answer file's name (when its session started) to the answer's last write (when it said READY). A build that follows
// plan sessions or took over from failed builds adds their cost: its .how names them (4th line the plan sessions' answer
// files, 5th the failed builds'; runner/ts/session.ts), so an item's plan and retry are in its cost.
import { tagOf } from './items.ts'
import { sizeKind } from './shipping.ts'
import { unitsOf } from './cost.ts'
import { round } from './clock.ts'
import { asRecord, out, readJson, replace, splitLines, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { logsOf } from './transcript.ts'

export type Built = { units: number; size: string; kind: string; minutes?: number | null }   // null: its answer gone
type Kept = Built | { units: null }                 // no build to go by: parked, cut short, gone, or its logs not read whole

const KEPT = 60                                     // the newest builds kept
const NEW = 2                                       // builds read for the first time in one read
const ENDED_MS = 12 * 3600 * 1000                   // no answer 12 h on: a session cut short or gone

const lastLine = (text: string) => splitLines(text.trim()).at(-1)?.trim() ?? ''
// Its result, as the runner takes it (runner/ts/session.ts): the last READY, WAITING, FAILED or PARKED line
export const resultOf = (answer: string) => splitLines(answer).filter((l) => /^(READY|WAITING|FAILED|PARKED) /.test(l)).at(-1) ?? ''

// How long the build of <answer> (sessions/20261013-231107-build.txt) took, minutes; null with its answer gone
async function took(io: Io, answer: string): Promise<number | null> {
  const m = /(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)?-[^/]*$/.exec(answer)
  const at = await io.stat(answer)
  if (!m || !at) return null
  const [y, mo, d, h, mi, sec] = m.slice(1).map((x) => Number(x || 0)) as [number, number, number, number, number, number]
  return round((at.mtimeMs - new Date(y, mo - 1, d, h, mi, sec).getTime()) / 60000, 1)
}

// What the sessions named on the .how's 4th and 5th lines cost together, M units: each by its answer file's name in the
// same folder; one with no session id or no log is nothing (a plan whose log is gone), one not read whole is null
async function namedCost(io: Io, f: Files, how: string[]): Promise<number | null> {
  let units = 0
  for (const name of [how[3] ?? '', how[4] ?? ''].flatMap((l) => l.split(/\s+/)).filter((n) => /^[\w.-]+$/.test(n))) {
    const sid = lastLine((await io.read(f.answers + '/' + name + '.sid')) ?? '')
    for (const path of sid ? await logsOf(io, sid, '') : []) {
      const read = await unitsOf(io, path)
      if (read === null) return null
      units += read
    }
  }
  return units / 1e6
}

// The item's size and kind: pr-watch's builds from WORK.md (shipping.ts), the tools' from work.md, as each was built
async function tagged(io: Io, f: Files, lane: string, sha: string, item: string): Promise<[string, string]> {
  if (lane !== 'tools') return sizeKind(io, item, sha, lane === 'bugs' ? 'pr-watch-bugs' : lane === 'testfix' ? 'pr-watch-testfix' : 'pr-watch-dev')
  for (const text of [await out(io, 'git', '-C', io.tools, 'show', sha + '~1:./work.md'), (await io.read(f.workMd)) ?? '']) {
    const tag = tagOf(text, item)
    if (tag) return [tag.size, tag.kind]
  }
  return ['', '']
}

// One build session, by its answer file: its cost, size and kind once it said READY; null while it runs
async function readBuild(io: Io, f: Files, answer: string): Promise<Kept | null> {
  const said = resultOf((await io.read(answer)) ?? '')
  const ready = /^READY (\S+) ?(.*)$/.exec(said)
  if (!ready) {
    const at = (await io.stat(answer)) ?? (await io.stat(answer + '.sid'))
    return said || !at || io.now.getTime() - at.mtimeMs > ENDED_MS ? { units: null } : null
  }
  const [, sha = '', item = ''] = ready
  const sid = lastLine((await io.read(answer + '.sid')) ?? '')
  const logs = sid ? await logsOf(io, sid, '') : []
  let units = 0
  for (const path of logs) {
    const read = await unitsOf(io, path)
    if (read === null) return { units: null }
    units += read
  }
  if (!logs.length) return { units: null }
  const how = splitLines((await io.read(answer + '.how')) ?? '')
  const lane = (how[1] ?? '').trim()
  const named = await namedCost(io, f, how)
  if (named === null) return { units: null }
  const [size, kind] = await tagged(io, f, lane, sha, item)
  return { units: units / 1e6 + named, size, kind, minutes: await took(io, answer) }
}

// The builds that finished, oldest first, each one's own cost in M units with its size and kind, and how long it took
export async function builds(io: Io, f: Files): Promise<Built[]> {
  const file = f.at('.build-costs.json')
  const store = asRecord(await readJson(io, file)) as Record<string, Kept>
  const names = (await io.list(f.answers)).map((e) => e.name)
    .filter((n) => n.endsWith('-build.txt.sid') && !n.startsWith('.')).map((n) => n.slice(0, -4)).sort((a, b) => Number(a > b) - Number(a < b)).slice(-KEPT)
  let read = 0
  let changed = Object.keys(store).some((n) => !names.includes(n))
  for (const name of names) {                       // kept before their minutes were: once each
    const kept = store[name]
    if (kept && kept.units !== null && kept.minutes === undefined) {
      kept.minutes = await took(io, f.answers + '/' + name)
      changed = true
    }
  }
  for (const name of [...names].reverse()) {
    if (name in store || read >= NEW) continue
    const kept = await readBuild(io, f, f.answers + '/' + name)
    if (!kept) continue
    if (kept.units !== null) read++
    store[name] = kept
    changed = true
  }
  if (changed) await replace(io, file, JSON.stringify(Object.fromEntries(names.filter((n) => n in store).map((n) => [n, store[n]]))))
  return names.map((n) => store[n]).filter((k): k is Built => !!k && typeof k.units === 'number')
}
