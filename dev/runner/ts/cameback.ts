// Whether a PR Watch error came back after its fix shipped (the maintainer, 2026-10-12: "I hope they're new errors, in
// a sense we are improving, and not fixing the same thing over and over again").
//
// The version an error happened on: the record's own, else the one installed then, read from the installed PR Watch's
// actions.log ("pr-watch auto-updated v1.156.0 -> v1.156.2 (app): ..."). An error on the fix's version or a later one
// came back; one on an older version, or on a version nothing tells, did not. errorwatch --take gives each record its
// version and --back checks it, then opens the queued item with the fix that did not hold. Pure: actions.log's text
// comes in (tools/errorwatch.mjs reads it, in PR Watch's state_dir: world.mjs appStateDir).
import { cut, TAG } from './queuefile.ts'

const UPDATED = /^(\S+) pr-watch (?:auto-)?updated (v[\d.]+) -> (v[\d.]+)/
export const OPENS = 'Came back after '             // the queued item's first words

export type Update = [string, string, string]      // when, from, to

// (when, from, to) for each update of PR Watch in actions.log's <text>, oldest first
export const updatesOf = (text: string): Update[] => text.split('\n')
  .map((l) => UPDATED.exec(l)).filter((m) => m !== null).map((m) => [m[1]!, m[2]!, m[3]!])

// The version installed at <at> (UTC, as PR Watch writes its times): the last update's before it, else the one the
// first update after it replaced; null when nothing tells
export function installed(at: unknown, found: Update[]): string | null {
  if (!at || typeof at !== 'string') return null
  const before = found.filter(([when]) => when <= at).map(([, , now]) => now)
  const after = found.filter(([when]) => when > at).map(([, old]) => old)
  return before.at(-1) ?? after[0] ?? null
}

// The version a record happened on: its own, else the one installed when it began failing
export const versionOf = (record: Record<string, unknown>, found: Update[]) =>
  (record.version as string) || installed(record.failingSince || record.firstSeen, found)

const INT = /^\s*[+-]?\d+\s*$/

// Its numbers, three at least (v1.156 is v1.156.0); null when it is no version
export function numbers(version: unknown): number[] | null {
  const parts = String(version || '').replace(/^v+/, '').split('.')
  if (!parts.every((p) => INT.test(p))) return null
  const found = parts.map(Number)
  while (found.length < 3) found.push(0)
  return found
}

// True when <version> has the fix that shipped in <fix>: the same version or a later one
export function holds(version: unknown, fix: unknown) {
  const have = numbers(version)
  const need = numbers(fix)
  if (have === null || need === null) return false
  for (let i = 0; i < Math.min(have.length, need.length); i++) if (have[i] !== need[i]) return have[i]! > need[i]!
  return have.length >= need.length
}

// The queued item's first line: the fix that did not hold, its version and its commit
export const opening = (fixTitle: string, fix: string, commit: string) =>
  `${OPENS}${fixTitle.trim().replace(/\.+$/, '')} (${fix}), commit ${cut(commit, 7)}: start from why that fix did not hold.`

// The item's text with <line> opening its body, right after its head (the bold title, then its *(size · kind)*, else
// the title alone); as it was when it opens so already
export function opened(text: string, line: string) {
  if (text.includes(OPENS)) return text
  const head = TAG.exec(text) ?? /\*\*[\s\S]+?\*\*/.exec(text)
  const at = head ? head.index + head[0].length : 0
  return text.slice(0, at) + ' ' + line + text.slice(at)
}
