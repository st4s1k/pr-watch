// An item built in parts: how many parts, which part is in flight and what it does, and how many shipped. The build
// prompt (runner/prompt.md) has a part's build write "Part N built <date>: <what>" in the item's own text and name the
// next part on WORK.md's "Next:" line ("Next: <title before its colon>, part N: <what it does>"); a part's commit says
// "<title before its colon>, part N: <what>". The maintainer, 2026-10-08, while part 2 of 5 was building: "did we
// start another round of one look across the app?", and of the Queue: "how am I supposed to know 1 queue item is 5
// builds?"
import { out, type Io } from './io.ts'
import { filesOf } from './paths.ts'
import { latestTag } from './shipping.ts'
import { escape, plain, title, titlePattern } from './text.ts'

export type Part = { n: number; words: string }
export type Parts = { total: number | null; built: number; next: Part | null }

const NUMBERS = ['one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve']

// The title before its colon: "One look across the app" for "One look across the app: each section one surface, …"
export function headOf(title: string) {
  const t = plain(title)
  return (t.includes(':') ? t.slice(0, t.indexOf(':')) : t).trim()
}

// A part's words on one line, up to its first bracket, semicolon or full stop
const wordsOf = (s: string) => s.replace(/\s+/g, ' ').split(/ \(|;|\.(?= |$)/)[0]!.trim()

// The item's own text in a WORK.md, found by its whole title (ten items may start "Move-out:"), one that runs onto the
// next lines too: from its bold title to the next item or section; "" when absent
export function itemText(text: string, item: string) {
  const m = new RegExp('^(?:\\d+\\. )?\\*\\*' + titlePattern(item) + '\\.?\\*\\*', 'm').exec(text)
  if (!m) return ''
  const rest = text.slice(m.index + m[0].length)
  const end = rest.search(/\n(?:\d+\. \*\*|## )/)
  return m[0] + (end >= 0 ? rest.slice(0, end) : rest)
}

// "Built in five parts" (or "5 parts"): how many; null when the text does not say
function totalOf(text: string) {
  const said = /\bBuilt in (\w+) parts\b/i.exec(text)?.[1]?.toLowerCase()
  if (!said) return null
  return /^\d+$/.test(said) ? Number(said) : NUMBERS.indexOf(said) + 1 || null
}

// The next part: WORK.md's "Next:" line when it names one of the item's parts, else the item's own "Next, part N:"
// (left as it was by a later part's build: never a part already built)
function nextOf(text: string, own: string, head: string, built: number): Part | null {
  const line = new RegExp('^Next(?: bug)?: ' + escape(head) + ', part (\\d+): (.+)$', 'm').exec(text)
  if (line) return { n: Number(line[1]), words: wordsOf(line[2]!) }
  const said = /\bNext, part (\d+): (.+)/.exec(own)
  if (said && Number(said[1]) > built) return { n: Number(said[1]), words: wordsOf(said[2]!) }
  return built ? { n: built + 1, words: '' } : null
}

// An item's parts in a WORK.md text, by its title; null when it is not built in parts, undefined when it is not there
export function partsIn(text: string, item: string): Parts | null | undefined {
  const own = itemText(text, item).replace(/\s+/g, ' ')
  if (!own) return undefined                                  // not in this text: the next one may have it
  const built = Math.max(0, ...[...own.matchAll(/\bPart (\d+) built\b/g)].map((m) => Number(m[1])))
  const total = totalOf(own)
  return total || built ? { total, built, next: nextOf(text, own, headOf(item), built) } : null   // its own text says so
}

// "One look across the app, part 2 of 5: the main page's rows"; without a total "…, part 2: …"
export const partTitle = (head: string, n: number, total: number | null, words: string) =>
  head + ', part ' + n + (total ? ' of ' + total : '') + (words ? ': ' + words : '')

// A part's commit title, "<head>, part N: <what it does>": its head, number and words; null for any other title
export function partSaid(subject: string) {
  const m = /^(.+?), part (\d+): (.+)$/.exec(plain(subject))
  return m ? { head: m[1]!, n: Number(m[2]), words: m[3]! } : null
}

const workAt = (io: Io, dir: string, ref: string) => () => out(io, 'git', '-C', dir, 'show', ref + ':WORK.md')

// The item's parts from the first of these WORK.md texts that has the item; null when none has it in parts
async function firstParts(item: string, texts: (() => Promise<string>)[]) {
  for (const text of texts) {
    const p = partsIn(await text(), item)
    if (p !== undefined) return p
  }
  return null
}

// The In flight card's words for an item (reader/flight.ts): a part built says its own number and words, from its
// commit's title (<sha>, and <subject> when known), and the total from that commit's WORK.md (or the one before: the
// last part takes the item out); a part being built, from the WORK.md its build folder builds on (its last commit: the
// build edits the file as it goes). An item with no parts keeps its own title
export async function partInFlight(io: Io, item: string, at: { folder: string; sha?: string; subject?: string }) {
  const f = filesOf(io)
  const main = workAt(io, f.repo, 'origin/main')
  if (at.sha) {
    const said = partSaid(at.subject ?? title(await out(io, 'git', '-C', f.repo, 'log', '-1', '--format=%s', at.sha)))
    if (!said) return item
    const sameItem = headOf(item) === said.head                // else <item> is the commit's own title: no total
    const p = sameItem ? await firstParts(item, [workAt(io, f.repo, at.sha), workAt(io, f.repo, at.sha + '~1'), main]) : null
    return partTitle(said.head, said.n, p?.total ?? null, said.words)
  }
  const p = await firstParts(item, [workAt(io, f.ws + '/' + at.folder, 'HEAD'), main])
  return p?.next ? partTitle(headOf(item), p.next.n, p.total, p.next.words) : item
}

// "One look across the app, part 2" for the card's "One look across the app, part 2 of 5: …": the same while the
// part builds and ships, though its words change (its toast, hooks/toasts.ts); any other title as it is
export const partKey = (item: string) => item.replace(/^(.+?, part \d+)(?: of \d+)?(?:: .*)?$/, '$1')

// How many of an item's parts shipped: the parts named by the commits in the newest release ("<head>, part N:"),
// newest first down to its part 1, none past the <most> it built (an older item with the same words before its colon
// had parts of its own)
export async function shippedParts(io: Io, head: string, most: number) {
  const repo = filesOf(io).repo
  const tag = await latestTag(io, repo)
  if (!tag) return 0
  const subjects = await out(io, 'git', '-C', repo, 'log', '--format=%s', '--fixed-strings', '--grep=' + head + ', part ', tag)
  const parts = new Set<number>()
  for (const p of subjects.split('\n').map(partSaid)) {
    if (p?.head !== head) continue
    if (p.n > most) break                                     // a part it has not built: an older item's
    parts.add(p.n)
    if (p.n === 1) break
  }
  return parts.size
}

// The Queue's note for an item built in parts (reader/queue.ts): its parts and how many shipped; null for any other
export async function queueParts(io: Io, text: string, item: string) {
  const p = partsIn(text, item)
  if (!p?.total) return null
  const built = Math.max(p.built, (p.next?.n ?? 1) - 1)     // "Part N built", or the part before the one named next
  return { total: p.total, shipped: await shippedParts(io, headOf(item), Math.min(built, p.total)) }
}
