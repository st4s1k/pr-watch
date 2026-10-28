// Two git merge drivers the runners' replays and parks pick with (shipworld.mjs's drivers, runner/changelog.attributes),
// each run as run-queue.sh <name> %O %A %B, the result written to %A. Pure: tools/ratchet-merge.mjs and
// tools/changelog-merge.mjs read and write the files.

type Json = null | boolean | number | string | Json[] | { [key: string]: Json }
type Dict = { [key: string]: Json }

const isDict = (x: unknown): x is Dict => x !== null && typeof x === 'object' && !Array.isArray(x)
const has = (d: Dict, k: string) => Object.hasOwn(d, k)

// JSON as Python's json.dumps writes it with indent and sort_keys: keys sorted at every level, ", " never at a line's
// end, every sign past ASCII as \uXXXX (the ratchet's file is written by PR Watch's Python tests too: the same bytes)
export function pythonJson(v: Json | undefined, indent: number, level = 0): string {
  const ascii = (s: string) => JSON.stringify(s).replace(/[\u007f-￿]/g, (c) => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'))
  if (v === null || v === undefined) return 'null'
  if (typeof v === 'string') return ascii(v)
  if (typeof v !== 'object') return String(v)
  const pad = '\n' + ' '.repeat(indent * (level + 1))
  const end = '\n' + ' '.repeat(indent * level)
  if (Array.isArray(v)) return v.length ? '[' + pad + v.map((x) => pythonJson(x, indent, level + 1)).join(',' + pad) + end + ']' : '[]'
  const keys = Object.keys(v).sort((a, b) => Number(a > b) - Number(a < b))
  return keys.length ? '{' + pad + keys.map((k) => ascii(k) + ': ' + pythonJson(v[k], indent, level + 1)).join(',' + pad) + end + '}'
    : '{}'
}

// Python's ==: the same data, a missing key the same as null
const same = (a: Json | undefined, b: Json | undefined) => pythonJson(a, 0) === pythonJson(b, 0)

// ratchet-merge %O %A %B: pr-watch's tests/architecture.json (the ratchet: counts that only go down, raised on purpose
// with --raise) when the two runners' items meet. Each number is a count (lines of a file, bytes, starts), so both
// sides' changes add up: ours + theirs - base; a key one side added or removed follows that side. The result goes to
// %A, keys sorted as the tests write them.
export function ratchetMerge(b: Json | undefined, o: Json | undefined, t: Json | undefined): Json | undefined {
  if (isDict(o) || isDict(t)) {
    const [bd, od, td] = [b, o, t].map((x) => (isDict(x) ? x : {})) as [Dict, Dict, Dict]
    const out: Dict = {}
    for (const k of [...new Set([...Object.keys(od), ...Object.keys(td)])].sort((a, b) => Number(a > b) - Number(a < b))) {
      if (!has(td, k) && has(bd, k) && same(od[k], bd[k])) continue   // theirs removed it, ours left it as it was
      if (!has(od, k) && has(bd, k) && same(td[k], bd[k])) continue
      const merged = has(od, k) && has(td, k) ? ratchetMerge(bd[k], od[k], td[k]) : has(od, k) ? od[k] : td[k]
      out[k] = merged === undefined ? null : merged
    }
    return out
  }
  if (typeof o === 'number' && typeof t === 'number') return typeof b === 'number' ? o + t - b : Math.max(o, t)
  return same(t, b) ? o : t
}

// The '### ' sections under '## Unreleased', as [title, text] in order
function unreleased(text: string): [string, string][] {
  const m = /^## Unreleased\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(text)
  if (!m) return []
  return (m[1] ?? '').split(/^(?=### )/m).filter((s) => s.startsWith('### '))
    .map((s) => [s.split('\n')[0] ?? '', s.replace(/\n+$/, '') + '\n\n'])
}

// changelog-merge %O %A %B: pr-watch's CHANGELOG.md, when a queue item is replayed over a release commit. The result
// (written to %A) is the other side's file (%A: main, with the release) plus the "### " sections the item (%B) added
// under "## Unreleased" (those not in %O, and whose title is not already anywhere in %A), on top of Unreleased.
export function changelogMerge(base: string, ours: string, theirs: string) {
  const known = new Set(unreleased(base).map(([title]) => title))
  const inOurs = new Set(ours.split('\n').filter((l) => l.startsWith('### ')))   // a replay must not add it twice
  const added = unreleased(theirs).filter(([title]) => !known.has(title) && !inOurs.has(title)).map(([, body]) => body).join('')
  if (!added) return ours
  const head = /^## Unreleased\n\n?/m.exec(ours)
  if (head) return ours.slice(0, head.index + head[0].length) + added + ours.slice(head.index + head[0].length)
  const first = /^## /m.exec(ours)
  if (!first) throw new Error('no "## " heading in the file to put Unreleased above')
  return ours.slice(0, first.index) + '## Unreleased\n\n' + added + ours.slice(first.index)
}
