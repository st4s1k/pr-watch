// The reader's small pieces: ticket keys, Markdown to plain words, paths, branch names. Pure.

export const KEY = /\b([A-Z][A-Z0-9]+-\d+)\b/g
export const isKey = (s: string) => /^[A-Z][A-Z0-9]+-\d+$/.test(s)
export const keysIn = (s: string): string[] => [...String(s || '').matchAll(KEY)].map((m) => m[1]!)
export const STEPS = ['Branch', 'Code', 'Tests', 'Verify', 'Hand over', 'Merged'] as const
export type StepName = (typeof STEPS)[number]
export const CLOSED = new Set(['closed', 'done', "won't do", 'resolved', 'cancelled', 'canceled'])

export const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

// Markdown to plain text for a terminal line: no backticks or bold, one space between words
export const plain = (s: string) => String(s || '').replace(/\*\*|`/g, '').replace(/\s+/g, ' ').trim()

// The text up to its first "; " or ". ". Not at an arrow: "0.1.58 → 0.1.60" is one fact
export const firstClause = (s: string) => plain(s).split(/;\s|\.\s/)[0] || ''

// `s` without any of `chars` at either end (Python's str.strip(chars))
export function trimChars(s: string, chars: string): string {
  let a = 0
  let b = s.length
  while (a < b && chars.includes(s[a]!)) a += 1
  while (b > a && chars.includes(s[b - 1]!)) b -= 1
  return s.slice(a, b)
}

export const short = (key: string) => key.split('-').at(-1) || key

// Paths, as POSIX writes them
export const basename = (p: string) => p.replace(/\/+$/, '').split('/').at(-1) || ''
export const dirname = (p: string) => {
  const t = p.replace(/\/+$/, '')
  const i = t.lastIndexOf('/')
  return i <= 0 ? (i === 0 ? '/' : '.') : t.slice(0, i)
}
export const join = (...parts: string[]) => parts.filter(Boolean).join('/').replace(/\/+/g, '/')

// The key a branch carries, of `keys`: feature/KEY, feature/KEY-<suffix>, fix/KEY, KEY-<suffix>
export function keyOf(branch: string, keys: readonly string[]): string {
  return keys.find((k) => new RegExp('(^|/)' + escapeRe(k) + '(-|$)').test(branch)) || ''
}

// Whether `text` names `key` as a whole key: "[ABC-12] Fix", "feature/ABC-12-retry"; not ABC-123, not XABC-12
export const namesKey = (text: string, key: string) => new RegExp('(^|[^A-Za-z0-9])' + escapeRe(key) + '(?![0-9])', 'i').test(text)

// feature/KEY-<suffix> → feature/KEY
export function branchStem(branch: string, key: string): string {
  const m = new RegExp('(^|/)' + escapeRe(key) + '(?=-|$)').exec(branch)
  return m ? branch.slice(0, m.index + m[0].length) : branch
}

// The repos a subtask's Where cell names, home first: the names at its start, separated by commas
// ("pricing, platform"). The first name not followed by a comma ends the list ("platform #353, merged" is platform).
export function whereRepos(where: string): string[] {
  const m = /^\s*`?([\w.-]+)`?((?:\s*,\s*`?[\w.-]+`?)*)/.exec(where || '')
  return m ? [m[1]!, ...(m[2]!.match(/[\w.-]+/g) || [])] : []
}

// A repo's short name beside this one: what its name adds to the part both share (acme-platform beside
// acme-svc-billing: platform)
// The part of a repo's name that tells it from the folders beside it, for the session's name: acme-svc-billing
// beside acme-orders is "billing"; the whole name when no neighbour shares its start
export function repoPart(name: string, neighbours: readonly string[]): string {
  const a = name.split('-')
  let cut = 0
  for (const b of neighbours.filter((n) => n !== name).map((n) => n.split('-'))) {
    let i = 0
    while (i < Math.min(a.length - 1, b.length) && a[i] === b[i]) i += 1
    cut = Math.max(cut, i)
  }
  return a.slice(cut).join('-')
}

export function repoAlias(service: string, name: string): string {
  const a = service.split('-')
  const b = name.split('-')
  let i = 0
  while (i < Math.min(a.length, b.length) - 1 && a[i] === b[i]) i += 1
  return b.slice(i).join('-') || name
}

// Run `work` over `items`, at most `n` at a time, keeping their order
export async function pool<T, R>(items: readonly T[], n: number, work: (item: T) => Promise<R>): Promise<R[]> {
  const out: R[] = new Array(items.length)
  let next = 0
  const lane = async () => {
    while (next < items.length) {
      const i = next++
      out[i] = await work(items[i]!)
    }
  }
  await Promise.all(Array.from({ length: Math.min(n, items.length) }, lane))
  return out
}
