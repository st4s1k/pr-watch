// What a runner session cost so far, in M units, from its own logs: each reply's tokens weighed by units() below
// (usage/usage.ts weighs with it too) (output 5, input 1, cache write 1.25 for 5 min or 2 for 1 h, cache read 0.1; Fable 2.0, Sonnet 0.6 of
// Opus, Haiku 0.2), each reply once. A log is read on from where the last read stopped (its place, its sum and its
// last reply keys kept in state/.progress-cost-places.json), a part at a time: a log grows while its session runs,
// and may be past what one read takes. Given a moment, the replies from it on are summed apart too (`week`: the
// runners' shares of the week, shares.ts).
import { round } from './clock.ts'
import { asRecord, readJson, replace, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { logsOf, recordOf } from './transcript.ts'

// Each model's weight against Opus (list price: Fable 5.2 $8/$40 per M, Opus 5.5 $4/$20)
const MODEL: [string, number][] = [['opus', 1.0], ['fable', 2.0], ['sonnet', 0.6], ['haiku', 0.2]]
const KEYS = 200                                     // reply keys kept per log: a reply's lines come together
const OTHERS = 20                                    // logs of ended sessions kept

export type Kept = { at: number; units: number; keys: string[]; week?: number }
const num = (v: unknown) => (typeof v === 'number' ? v : 0)

// One reply's units
export function units(usage: Record<string, unknown>, model: string) {
  const written1h = num(asRecord(usage.cache_creation).ephemeral_1h_input_tokens)
  const written5m = num(usage.cache_creation_input_tokens) - written1h
  const raw = num(usage.input_tokens) + 1.25 * written5m + 2 * written1h + 0.1 * num(usage.cache_read_input_tokens) + 5 * num(usage.output_tokens)
  return raw * (MODEL.find(([name]) => model.includes(name))?.[1] ?? 1.0)
}

// The units of these log lines, each reply once (by its message id and request id); those from `from` (ms) on in
// `week` too
export function addLines(lines: string[], kept: Kept, from?: number) {
  const seen = new Set(kept.keys)
  for (const line of lines) {
    if (!line.includes('"usage"')) continue
    let row: Record<string, unknown>
    try {
      row = asRecord(JSON.parse(line))
    } catch {
      continue
    }
    const message = asRecord(row.message)
    const usage = message.usage
    if (!usage || typeof usage !== 'object' || !row.timestamp) continue
    const key = String(message.id) + ' ' + String(row.requestId)
    if (seen.has(key)) continue
    seen.add(key)
    kept.keys.push(key)
    const u = units(usage as Record<string, unknown>, typeof message.model === 'string' ? message.model : '')
    kept.units += u
    if (from !== undefined && Date.parse(String(row.timestamp)) >= from) kept.week = (kept.week ?? 0) + u
  }
  kept.keys = kept.keys.slice(-KEYS)
}

// A log read on from its kept place: the whole lines past it (with `since`, its replies from then on summed apart)
export async function readOn(io: Io, path: string, kept: Kept, since?: number): Promise<Kept> {
  const size = (await io.stat(path))?.size ?? 0
  const from: Kept = size < kept.at ? { at: 0, units: 0, keys: [] } : { ...kept, keys: [...kept.keys] }   // a new file under the name
  if (size === from.at) return from
  const ran = await io.run(['/usr/bin/tail', '-c', '+' + (from.at + 1), path], 60000)
  const end = ran.out.lastIndexOf('\n')
  if (end < 0 && ran.cut) {                         // one line past 4 MiB (a big file read or written): no reply, gone past
    from.at += new TextEncoder().encode(ran.out).length
    return from
  }
  if (end < 0) return from                          // a line still being written: the next read takes it
  const whole = ran.out.slice(0, end + 1)
  addLines(whole.split('\n'), from, since)
  from.at += new TextEncoder().encode(whole).length
  return from
}

// The units of a whole log, read a part at a time (a session that ended: its log grows no more); null when a read
// stopped short of its end
export async function unitsOf(io: Io, path: string): Promise<number | null> {
  let kept: Kept = { at: 0, units: 0, keys: [] }
  for (;;) {
    const next = await readOn(io, path, kept)
    if (next.at === kept.at) return next.at === ((await io.stat(path))?.size ?? -1) ? next.units : null
    kept = next
  }
}

export type Costs = { store: Record<string, Kept>; read: Set<string> }

// What the Claude session <pid> cost so far, in M units; null when its record is not there
export async function cost(io: Io, pid: string, costs: Costs) {
  const record = await recordOf(io, pid)
  if (!record) return null
  let total = 0
  for (const path of await logsOf(io, record.sid, record.cwd)) {
    const was = asRecord(costs.store[path])
    const kept = await readOn(io, path, { at: num(was.at), units: num(was.units), keys: Array.isArray(was.keys) ? was.keys.map(String) : [] })
    costs.store[path] = kept
    costs.read.add(path)
    total += kept.units
  }
  return round(total / 1e6, 2)
}

// The kept places, read once a read; save() writes them back after it, the logs of ended sessions trimmed to the last few
export async function costsOf(io: Io, f: Files) {
  const file = f.at('.progress-cost-places.json')
  const costs: Costs = { store: asRecord(await readJson(io, file)) as Record<string, Kept>, read: new Set() }
  const before = JSON.stringify(costs.store)
  const save = async () => {
    const paths = Object.keys(costs.store)
    const ended = paths.filter((p) => !costs.read.has(p)).slice(-OTHERS)
    const text = JSON.stringify(Object.fromEntries([...ended, ...costs.read].map((p) => [p, costs.store[p]])))
    if (text !== before) await replace(io, file, text)
  }
  return { costs, save }
}
