// Whether a PR Watch error came back after its fix shipped (the maintainer, 2026-10-12: "I hope they're new errors, in
// a sense we are improving, and not fixing the same thing over and over again").
//
// The version an error happened on is the record's own "version" field (errorwatch --take); one without it reads "not
// back". An error on the fix's version or a later one came back; one on an older version, or on none, did not.
// errorwatch --back checks it, then opens the queued item with the fix that did not hold. Pure.
import { cut, TAG } from './queuefile.ts'
export const OPENS = 'Came back after '             // the queued item's first words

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
