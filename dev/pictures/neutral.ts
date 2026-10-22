// A mockup page with neutral names, for the pictures that go into PR Watch's tracked files (run-queue.sh
// side-by-side). PR Watch's rule: no personal or company strings in tracked files; mockups show real ticket keys, repos
// and teammates' names (found 2026-10-13: parts 1 to 4 of "My PRs' opened card ..." put them in tests/looks/).
// Swapped in the page's text and in a field's shown value, never in its tags, styles or scripts:
// - a ticket key (XYZ-3937) becomes API-3937, as the dashboard's gallery writes them; API- and ABC- keys stay;
// - PR Watch's config: each repo's name, GitHub name and owner, your login, the GitHub host, the Jira site and team,
//   the reference repos' folders;
// - the words in neutral-words.txt and in this Mac's neutral-words.local.txt (git ignores it): teammates' names,
//   the company's words;
// - each login and name in PR Watch's authors.json (in the config's state_dir): a gallery one (dora-ivy, Dora Ivy);
//   found 2026-10-13: a teammate's login was only there.
// A picture inside the page (a screenshot) is blurred: its words cannot be swapped. Pure: the files are read by
// neutral.mjs.

export type Pair = [real: string, neutral: string]
type Json = Record<string, unknown>

export const REPOS = ['api', 'web', 'billing', 'ledger', 'jobs', 'search', 'auth', 'reports']   // the gallery's first
export const PEOPLE = ['dora-ivy', 'ana-lee', 'bo-reid', 'dan-moss', 'eli-park', 'fay-wu', 'mia-kos', 'nico-ray',
  'sam-oak', 'tia-park', 'zoe-hart']                 // the gallery's logins (dashboard/ui/dropdown)
const W = String.raw`\p{L}\p{N}_`                    // Python's \w
const KEY = new RegExp(String.raw`(?<![${W}-])([A-Z][A-Z0-9]{1,9})-(\p{Nd}+)(?![${W}])`, 'gu')   // XYZ-3937, XYZ-023
// the gallery's and the tour's keys, and names that only look like one
export const KEPT = new Set(['API', 'ABC', 'PAY', 'UTF', 'ISO', 'SHA', 'RFC', 'HTTP', 'TLS', 'ADR'])
const TAG = /(<[^>]*>)/
const SHOWN = /(\b(?:value|placeholder)\s*=\s*")([^"]*)(")/gi   // a tag's words that show on screen
const COMMON = new Set(['www', 'github', 'com', 'net', 'org', 'io', 'atlassian'])   // a host's words that name nobody
const BLUR = '<style>img:not([src$=".svg"]):not([src^="data:image/svg"]) { filter: blur(5px); }</style>'   // screenshots

const length = (text: string) => [...text].length   // in code points, as Python counts
const isString = (v: unknown): v is string => typeof v === 'string'
const isRecord = (v: unknown): v is Json => typeof v === 'object' && v !== null && !Array.isArray(v)

// A word list's pairs: [real, neutral]
export function listed(text: string): Pair[] {
  const pairs: Pair[] = []
  for (const line of text.split(/\r\n|\r|\n/)) {
    const kept = line.split('#', 1)[0]!
    const at = kept.indexOf('=')
    const neutral = at < 0 ? '' : kept.slice(at + 1).trim()
    if (neutral) pairs.push([kept.slice(0, at).trim(), neutral])
  }
  return pairs
}

// A host and its words that may name the company: github.corp.com → github.example.com, and corp → acme
export function hosts(address: unknown, neutral: string): [unknown, string][] {
  const name = (isString(address) ? address : '').replace(/^\w+:\/\/|\/.*$/g, '')
  return [[name, neutral], ...name.split('.').filter((w) => !COMMON.has(w.toLowerCase())).map((w): [string, string] => [w, 'acme'])]
}

// The pairs whose real word is long enough to swap: a word of 1 or 2 letters is in too many others
export const wordsOnly = (pairs: [unknown, string][]): Pair[] =>
  pairs.filter((p): p is Pair => isString(p[0]) && length(p[0]) >= 3)

const lastName = (folder: string) => folder.replace(/\/+$/, '').split('/').pop() ?? ''

// The real words in PR Watch's config (<config>: its object, {} when none), each with its neutral one
export function configured(config: Json): Pair[] {
  if (!Object.keys(config).length) return []
  const pairs: [unknown, string][] = [...hosts(config.jira_site, 'example.atlassian.net'),
    ...hosts(config.github_host, 'github.example.com'), [config.me, 'you'], [config.jira_team, 'Team']]
  const repos = Array.isArray(config.repos) ? config.repos : []
  repos.forEach((repo: unknown, at) => {
    const r = isRecord(repo) ? repo : {}
    const neutral = REPOS[at] ?? `repo${at + 1}`
    const full = isString(r.repo) ? r.repo : ''
    const cut = full.indexOf('/')
    const [owner, github] = cut < 0 ? [full, ''] : [full.slice(0, cut), full.slice(cut + 1)]
    pairs.push([r.repo, `acme/${neutral}`], [github, neutral], [r.name, neutral], [owner, 'acme'])
  })
  const folders = Array.isArray(config.reference_repos) ? config.reference_repos : []
  folders.forEach((folder: unknown, at) => {
    if (isString(folder)) pairs.push([lastName(folder), at === 0 ? 'reference' : `reference-${at + 1}`])
  })
  return wordsOnly(pairs)
}

// authors.json's logins, each with its display name (null when it has none), a login once in any case:
// {"names": {"<host>/<login>": {"name"}}, "prs": [["<repo>#<n>", login]]} (bin/cards/authors.py)
export function people(data: Json): Map<string, string | null> {
  const found = new Map<string, string | null>()
  const seen = new Set<string>()
  const add = (login: unknown, name: unknown) => {
    if (isString(login) && login && !seen.has(login.toLowerCase())) {
      seen.add(login.toLowerCase())
      found.set(login, isString(name) ? name : null)
    }
  }
  if (isRecord(data.names)) {
    for (const [key, value] of Object.entries(data.names)) add(key.slice(key.lastIndexOf('/') + 1), isRecord(value) ? value.name : null)
  }
  if (Array.isArray(data.prs)) for (const pair of data.prs) if (Array.isArray(pair) && pair.length === 2) add(pair[1], null)
  return found
}

const capitalize = (part: string) => part.slice(0, 1).toUpperCase() + part.slice(1).toLowerCase()
const byLower = (a: string, b: string) => (a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : 0)

// Each login and name in PR Watch's authors.json (<data>, read from the config's state_dir) with a gallery one, in
// the logins' order: the first login becomes dora-ivy, its name Dora Ivy. Your own login is the config's ("you"),
// and so is your name
export function authors(config: Json, data: Json): Pair[] {
  const found = people(data)
  const me = isString(config.me) ? config.me : ''
  const logins = new Set([...found.keys()].map((l) => l.toLowerCase()))
  const named = (login: string, neutral: string): [unknown, string][] => {   // a name the cache could not read is the login itself
    const name = found.get(login)
    return name && !logins.has(name.toLowerCase()) ? [[name, neutral]] : []
  }
  const pairs: [unknown, string][] = []
  const others = [...found.keys()].filter((l) => l.toLowerCase() !== me.toLowerCase()).sort(byLower)
  others.forEach((login, at) => {
    const neutral = PEOPLE[at] ?? `user-${at + 1}`
    pairs.push([login, neutral], ...named(login, neutral.split('-').map(capitalize).join(' ')))
  })
  for (const login of found.keys()) if (me && login.toLowerCase() === me.toLowerCase()) pairs.push(...named(login, 'you'))
  return wordsOnly(pairs)
}

const isUpper = (t: string) => t === t.toUpperCase() && t !== t.toLowerCase()
const isLower = (t: string) => t === t.toLowerCase() && t !== t.toUpperCase()

// The neutral word in the found word's case: BRUNO → LENA, Bruno → Lena, bruno → lena
export function sameCase(found: string, neutral: string): string {
  if (length(found) > 1 && isUpper(found)) return neutral.toUpperCase()
  if (isLower(found)) return neutral.toLowerCase()
  return isUpper(found.slice(0, 1)) ? neutral.slice(0, 1).toUpperCase() + neutral.slice(1) : neutral
}

// Python's re.escape: the same pattern text, so readwords.swift (ICU) gets what it always got
export const escape = (word: string) => word.replace(/[()[\]{}?*+\-|^$\\.&~# \t\n\r\v\f]/g, '\\$&')

// One regular expression for the words, in any case, each whole or one part of a CamelCase name (found 2026-10-14:
// "InvoiceGradingConfig.java" passed). A word starts at the name's start, or at a capital after a small letter or a
// digit; it ends at the name's end, or before a capital or a digit. So "nxtInvoice" is caught, and "borders" keeps its
// "orders". Read alike by node (no u flag: its escapes are Python's) and by readwords.swift (ICU)
export const named = (words: Iterable<string>) => String.raw`(?i:(?:(?<![A-Za-z0-9])|(?-i:(?<=[a-z0-9])(?=[A-Z])))(` +
  [...words].map(escape).join('|') + String.raw`)(?:(?![A-Za-z0-9])|(?-i:(?=[A-Z0-9]))))`

// The text with its ticket keys and real words made neutral
export function swap(text: string, pairs: Pair[]): string {
  text = text.replace(KEY, (all, key: string, n: string) => (KEPT.has(key) ? all : `API-${n}`))
  const lookup = new Map<string, string>()
  for (const [real, neutral] of pairs) lookup.set(real.toLowerCase(), neutral)
  const reals = [...lookup.keys()].sort((a, b) => length(b) - length(a))
  if (!reals.length) return text
  return text.replace(new RegExp(named(reals), 'g'), (_, found: string) => sameCase(found, lookup.get(found.toLowerCase()) ?? found))
}

// The page with neutral names in its text and its pictures blurred
export function page(html: string, pairs: Pair[]): string {
  const parts = html.split(TAG)
  let inside: string | null = null
  parts.forEach((part, at) => {
    if (at % 2) {                                    // a tag: a style or a script's text is not the page's text
      const name = /^<\/?\s*([\p{L}\p{N}_]+)/u.exec(part)?.[1]?.toLowerCase() ?? ''
      if (part.startsWith('</')) inside = name === inside ? null : inside
      else if (name === 'style' || name === 'script') inside = name
      if (!inside) parts[at] = part.replace(SHOWN, (_, a: string, words: string, b: string) => a + swap(words, pairs) + b)
    } else if (!inside) parts[at] = swap(part, pairs)
  })
  const made = parts.join('')
  const at = made.toLowerCase().indexOf('</head>')
  return at >= 0 ? made.slice(0, at) + BLUR + made.slice(at) : BLUR + made
}
