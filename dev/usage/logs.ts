// usage.ts's reading of Claude Code's session logs (~/.claude/projects/**/*.jsonl): every reply records its tokens,
// weighed in units (the board's reader/cost.ts units()), each reply once (message id + request id); a cache of per-file
// totals (by size and mtime, usage/usage-cache.json) keeps reruns fast. With the world usage reads and writes through
// (usageworld.mjs makes it) and the few Python ways the usage modules share: a moment read from ISO words, a sum. Pure.
import { units } from '../devboard/hooks/reader/cost.ts'
import { cut } from '../runner/ts/queuefile.ts'
import type { Row } from './builds.ts'
import { DAY, isDict, isOSError, isValueError, type Moment, parseIso, truthy, ValueError } from './py.ts'

// What usage reads and writes: Claude Code's logs, its own files beside it (usage/) and the gate's in state/
export type Files = { cache: string; calibration: string; live: string; anchor: string; workday: string; refill: string;
  gate: string; held: string; pieces: string; override: string; sessions: string }

export type Log = { path: string; size: number; mtime: number; mtimeUs: number }   // mtime: os.stat's float of seconds

export type UsageWorld = {
  root: string                                       // Claude Code's session logs: ~/.claude/projects
  home: string                                       // $HOME: who() names a project folder from it
  files: Files
  now(): number                                      // microseconds
  read(path: string): string | null                  // a file's text; null when it is not there or cannot be read
  log(path: string): string                          // a session log's text; throws when it cannot be read
  write(path: string, text: string): void            // straight over it, as open(path, "w")
  replace(path: string, text: string): void          // tmp + rename: the gate and the board's run may write at once
  remove(path: string): void                         // not there: nothing
  exists(path: string): boolean
  logs(): Log[]                                      // every ROOT/**/*.jsonl in glob's order; throws when one went while read
  sessionLogs(sid: string): string[]                 // ROOT/*/<sid>.jsonl, then ROOT/*/<sid>/**/*.jsonl, in glob's order
  answers(folder: string): { name: string; text: () => string | null }[] | null   // sessions/; null: no folder
  fetch(): Promise<unknown>                          // Anthropic's usage numbers, null with no login; throws when it fails
  out(line: string): void
  err(text: string): void
}

export const WEEK = 7 * DAY                          // microseconds, as every span here

// parse(): ISO words to a moment; null for none (no 5 h window open has no reset time); ValueError for words it cannot read
export function parseOr(text: unknown): number | null {
  return moment(text)?.us ?? null
}

export function moment(text: unknown): Moment | null {
  if (!truthy(text)) return null
  const at = parseIso(text)
  if (!at) throw new ValueError(`Invalid isoformat string: ${JSON.stringify(text)}`)
  return at
}

// A moment Python would have failed to subtract (None): a TypeError
export function need(at: number | null): number {
  if (at === null) throw new TypeError('NoneType')
  return at
}

export const jsonOf = (text: string | null): unknown => JSON.parse(text ?? '')   // OSError: null, ValueError: bad JSON; both throw

export const sum = (rows: Row[], keep: (r: Row) => boolean) => rows.reduce((n, r) => (keep(r) ? n + r.units : n), 0)

// [(ISO time, units, output tokens)] for one log's text, each reply once
export function replies(text: string): [string, number, unknown][] {
  const seen = new Set<string>()
  const out: [string, number, unknown][] = []
  for (const line of text.split('\n')) {
    if (!line.includes('"usage"')) continue
    let row: unknown
    try {
      row = JSON.parse(line)
    } catch {
      continue
    }
    if (!isDict(row)) continue
    const message = truthy(row.message) ? row.message : {}
    if (!isDict(message)) continue
    const usage = message.usage
    if (!isDict(usage) || !truthy(row.timestamp)) continue
    const id = JSON.stringify([message.id ?? null, row.requestId ?? null])
    if (seen.has(id)) continue
    seen.add(id)
    out.push([row.timestamp as string, units(usage, typeof message.model === 'string' ? message.model : ''),
      'output_tokens' in usage ? usage.output_tokens : 0])
  }
  return out
}

export const rowsOf = (entries: unknown[], path: string): Row[] => entries.map((e) => {
  const [t, u, o] = e as [unknown, number, number]
  return { at: need(parseOr(t)), units: u, output: o, path }
})

// Every reply in the logs written since `since`, read again only when a log's size or mtime changed (the cache)
export function loadAll(w: UsageWorld, since: number): Row[] {
  let cache: unknown
  try {
    cache = jsonOf(w.read(w.files.cache))
  } catch {
    cache = {}
  }
  const kept = isDict(cache) ? cache : {}
  const rows: Row[] = []
  const fresh: Record<string, unknown> = {}
  for (const log of w.logs()) {
    if (log.mtimeUs < since) continue
    const stamp = `${log.size}:${Math.trunc(log.mtime)}`
    let entry = kept[log.path]
    if (!isDict(entry) || entry.stamp !== stamp || !Array.isArray(entry.replies)) entry = { stamp, replies: replies(w.log(log.path)) }
    fresh[log.path] = entry
    rows.push(...rowsOf((entry as { replies: unknown[] }).replies, log.path))
  }
  w.replace(w.files.cache, JSON.stringify(fresh))
  return rows.filter((r) => r.at >= since)
}

// The replies of these sessions only: each one's log and its agents' logs, in any project folder
export function sessionRows(w: UsageWorld, sids: string[]): Row[] {
  const rows: Row[] = []
  for (const sid of sids) {
    if (!/^[0-9A-Za-z-]+$/.test(sid)) continue
    for (const path of w.sessionLogs(sid)) rows.push(...rowsOf(replies(w.log(path)), path))
  }
  return rows
}

// Who a log is: its project folder from ~ ("~/Workspace/pr/watch"), and a session, a subagent or a workflow
export function who(path: string, root: string, home: string): string {
  const rel = path.slice(root.length + 1).split('/')
  const project = cut(rel[0]!.replaceAll(home.replace(/[^A-Za-z0-9]/gu, '-') + '-', '~/').replaceAll('-', '/'), 40)
  const at = rel.indexOf('workflows')
  if (at >= 0) return `${project} workflow ${cut(rel[at + 1] ?? '', 12)}`
  return `${project} ${rel.includes('subagents') ? 'subagent' : 'session'}`
}

// The last 7 days' replies, as the plain run reads them each minute (the same cache); null when a log cannot be read
// (one gone while read, two runs at once)
export function weekRows(w: UsageWorld, now: number): Row[] | null {
  try {
    return loadAll(w, now - WEEK)
  } catch (e) {
    if (isOSError(e) || isValueError(e)) return null
    throw e
  }
}
