// A queue item as a small JSON file (the maintainer, 2026-10-27: "queue folders store only the json metadata items
// which point to the markdown content somewhere"): its fields are written once here (FIELDS), the `Item` type is made
// from them and the check walks them, so the type and the check cannot drift. The folder is the state:
// <lane>/<id>.json queued, parked|later|done/<lane>/<id>.json; the prose is items/<id>.md. Pure: runner/ts/item.mjs reads
// and writes. Here, not in runner/ts, because the board reads items too and cannot import outside devboard/.
// Also here: the one-item conversion of the old .item text (fromText), the old text rebuilt (textOf) and the orphan check.
import { TAG } from './items.ts'
import { FOLDERS, type FolderName } from './lanetable.ts'
import { BOLD } from './text.ts'

export const words = (text: string) => text.split(/\s+/).filter(Boolean).join(' ')

// An item file's bold title as written (its full stop and marks kept, one that runs onto its next line read whole), the
// title the runner names the item by and the commits carry; '' when it never closes
export const titleOf = (text: string) =>
  new RegExp('^' + BOLD).exec(words(text).replace(/^(- |\d+\. )/, ''))?.[1] ?? ''

export function noDots(text: string) {              // the full stops at its end off, and backticks and ** (sessions drop them from commit subjects)
  text = text.replace(/`|\*\*/g, '')
  let end = text.length
  while (end > 0 && text[end - 1] === '.') end--
  return text.slice(0, end)
}

type Guard<T> = (v: unknown) => v is T
type Spec<H extends string, T> = { how: H; is: Guard<T>; says: string }   // <says>: what a good value is, in a fault line
export type Refused = { refused: string }
export const isRefused = (x: unknown): x is Refused => isRec(x) && typeof x.refused === 'string'
const refused = (line: string): Refused => ({ refused: line })

function isRec(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v)
}
const only = (v: Record<string, unknown>, keys: string[]) => Object.keys(v).every((k) => keys.includes(k))
const oneOf = <T extends string>(set: readonly T[]) => (v: unknown): v is T => set.some((s) => s === v)
const matches = (re: RegExp) => (v: unknown): v is string => typeof v === 'string' && re.test(v)

export const LANES: readonly FolderName[] = FOLDERS.map((r) => r.folder)       // the queue's folders (lanetable.ts)
const SIZES = ['S', 'M', 'L', 'XL'] as const
const isKind = matches(/^[a-z]+(-[a-z]+)*$/)         // any one word of lowercase letters and hyphens (2026-11-04); the known six: order.ts
export type Lane = FolderName
export type State = 'queued' | 'parked' | 'later' | 'done'
const isLane = oneOf(LANES)

const isId = matches(/^\w[\w.-]*$/)
const isNeed = matches(/^\w[\w.-]*(?:#[1-9]\d*)?$/)   // an id, or <id>#<part number>
const isLine = (v: unknown): v is string => typeof v === 'string' && v.trim() !== '' && !v.includes('\n')
const isPath = (v: unknown): v is string => matches(/^items\/.+\.md$/)(v) && !String(v).split('/').includes('..')
const isPaths = (v: unknown): v is string[] => Array.isArray(v) && v.length > 0 && v.every(isPath)
const isAt = matches(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/)
const isTrue = (v: unknown): v is true => v === true
const isSha = matches(/^[0-9a-f]{7,40}$/)
export const isVersion = matches(/^v\d+\.\d+\.\d+$/)

type Why = { at: string; why: string }
const isWhy = (v: unknown): v is Why => isRec(v) && only(v, ['at', 'why']) && isAt(v.at) && isLine(v.why)

type Done = { sha?: string; version?: string }
const isDone = (v: unknown): v is Done => isRec(v) && only(v, ['sha', 'version']) && (v.sha !== undefined || v.version !== undefined)
  && (v.sha === undefined || isSha(v.sha)) && (v.version === undefined || isVersion(v.version))

type Step = { id: string; title: string; content?: string[]; done?: string }   // a step is done with its sha
const isStep = (v: unknown): v is Step => isRec(v) && only(v, ['id', 'title', 'content', 'done']) && isId(v.id) && isLine(v.title)
  && (v.content === undefined || isPaths(v.content)) && (v.done === undefined || isSha(v.done))

const need = <T>(is: Guard<T>, says: string): Spec<'need', T> => ({ how: 'need', is, says })   // always there
const maybe = <T>(is: Guard<T>, says: string): Spec<'maybe', T> => ({ how: 'maybe', is, says })   // there or left out
const list = <T>(is: Guard<T>, says: string): Spec<'list', T> => ({ how: 'list', is, says })   // each one is; [] when missing

// The fields, in the order the JSON is written
const FIELDS = {
  id: need(isId, 'a name of letters, digits, . _ -'),
  title: need(isLine, 'one non-empty line'),
  size: need(oneOf(SIZES), `one of ${SIZES.join(', ')}`),
  kind: need(isKind, 'one word of lowercase letters and hyphens'),
  lane: need(isLane, `one of ${LANES.join(', ')}`),
  content: need(isPaths, 'a list of paths items/….md'),
  queued: maybe(isAt, 'a time YYYY-MM-DD HH:MM'),
  pinned: maybe(isTrue, 'only true'),
  retry: maybe(isLine, 'one non-empty line'),
  confirmed: list(isLine, 'one non-empty line'),
  waits: list(isLine, 'one non-empty line'),
  needs: list(isNeed, 'an item id'),
  group: maybe(isId, 'an id'),
  steps: list(isStep, 'a step {id, title, content?, done?}'),
  valuable: maybe(isLine, 'one non-empty line'),
  parked: maybe(isWhy, '{at, why}'),
  cut: maybe(isWhy, '{at, why}'),
  done: maybe(isDone, '{sha?, version?}, one at least'),
  vip: maybe(isTrue, 'only true'),                    // built first as a VIP: Done shows its tag
}
type Fields = typeof FIELDS
type Of<S> = S extends { is: Guard<infer T> } ? T : never
type Keys<H extends string> = { [K in keyof Fields]: Fields[K]['how'] extends H ? K : never }[keyof Fields]
export type Item = { [K in Keys<'need'>]: Of<Fields[K]> } & { [K in Keys<'maybe'>]?: Of<Fields[K]> }
  & { [K in Keys<'list'>]: Of<Fields[K]>[] }

const LIST_KEYS = Object.entries(FIELDS).filter(([, f]) => f.how === 'list').map(([key]) => key)
const filled = (rec: Record<string, unknown>) => {    // its lists given as [] when missing
  for (const key of LIST_KEYS) if (rec[key] === undefined) rec[key] = []
  return rec
}
const show = (v: unknown) => (JSON.stringify(v) ?? 'nothing').slice(0, 60)

// The first fault of <rec> against FIELDS as one line without the file name, or null when it is an Item
function fault(rec: Record<string, unknown>): string | null {
  const unknownKey = Object.keys(rec).find((k) => !(k in FIELDS))
  if (unknownKey !== undefined) return `unknown key "${unknownKey}"`
  for (const [key, spec] of Object.entries(FIELDS)) {
    const v = rec[key]
    if (v === undefined) {
      if (spec.how === 'need') return `no ${key}`
      continue
    }
    if (spec.how === 'list') {
      const bad = Array.isArray(v) ? v.find((x) => !spec.is(x)) : v
      if (!Array.isArray(v) || bad !== undefined) return `${key} ${show(bad)} is not ${spec.says}`
    } else if (!spec.is(v)) return `${key} ${show(v)} is not ${spec.says}`
  }
  return null
}
const isItem = (v: unknown): v is Item => isRec(v) && fault(v) === null

// Where a path under dev/queue is: its state, its lane and its id (its file name); else Refused
export function whereOf(rel: string): { state: State; lane: Lane; id: string } | Refused {
  const m = /^(?:(parked|later|done)\/)?([a-z]+)\/([^/]+)\.json$/.exec(rel)
  const [, state, lane, id] = m ?? []
  if (!m || !isLane(lane) || id === undefined) return refused(`${rel}: not <lane>/<id>.json, nor parked|later|done/<lane>/<id>.json`)
  return { state: state === 'parked' || state === 'later' || state === 'done' ? state : 'queued', lane, id }
}

// <json> as an Item (its lists given as [] when missing), or Refused with one line naming the first fault; <rel> is its
// path under dev/queue: its folder gives the lane and its name the id
export function checkItem(json: unknown, rel: string): Item | Refused {
  const where = whereOf(rel)
  if (isRefused(where)) return where
  if (!isRec(json)) return refused(`${rel}: not a JSON object`)
  const rec = filled({ ...json })
  const bad = fault(rec)
  if (bad !== null) return refused(`${rel}: ${bad}`)
  if (rec.id !== where.id) return refused(`${rel}: id ${show(rec.id)} is not its file name "${where.id}"`)
  if (rec.lane !== where.lane) return refused(`${rel}: lane ${show(rec.lane)} but its folder is ${where.lane}`)
  return isItem(rec) ? rec : refused(`${rel}: not an item`)
}

// An item as the text of its file: fields in order, empty lists and missing ones left out
export function toJson(item: Item): string {
  const rec: Record<string, unknown> = item
  const out: Record<string, unknown> = {}
  for (const [key, spec] of Object.entries(FIELDS)) {
    const v = rec[key]
    if (v !== undefined && !(spec.how === 'list' && Array.isArray(v) && v.length === 0)) out[key] = v
  }
  return JSON.stringify(out, null, 2) + '\n'
}

// An item and its .md as the old .item text, for the readers that still parse lines until part 2c (group and steps have no
// line: no old reader knows them). Done or Shipped, then Parked, come last: lanepark.ts reads the last line. Code never
// parses the .md. A need is "Needs: item <id> done" (reader/needwait.ts reads it).
export function textOf(item: Item, md: string): string {
  const lines = [`**${item.title}** *(${item.size} · ${item.kind})*`]
  if (item.queued !== undefined) lines.push(`Queued: ${item.queued}`)
  if (item.pinned) lines.push('Pinned: first')
  if (item.retry !== undefined) lines.push(`Retry alone: ${item.retry}`)
  for (const id of item.needs) lines.push(`Needs: item ${id} done`)
  for (const wait of item.waits) lines.push(`Waits: ${wait}`)
  if (item.valuable !== undefined) lines.push(`Valuable: ${item.valuable}`)
  for (const said of item.confirmed) lines.push(`Confirmed: ${said}`)
  if (md.trim() !== '') lines.push(md.trim())
  if (item.done !== undefined) {
    lines.push(`${item.lane === 'tools' ? 'Done' : 'Shipped'}: ${[item.done.sha, item.done.version].filter(Boolean).join(' ')}`)
  }
  if (item.parked !== undefined) lines.push(`Parked: ${item.parked.at} · ${item.parked.why}`)
  if (item.cut !== undefined) lines.push(`Parked: ${item.cut.at} · cut: ${item.cut.why}`)
  return lines.join('\n') + '\n'
}

export type Converted = { item: Item; md: string; later: boolean; notes: string[] }

const KIND_OF: Record<Lane, Item['kind']> = { app: 'behaviour', tools: 'behaviour', refactor: 'behaviour', bugs: 'bug', tests: 'bug' }   // an item with no tag
const WHEN = '\\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}'

// An old .item text as the pair: the item's fields and the .md. <titles>: a title with its full stops off, its item's id
// (what "Pinned: after <title>" names). The tag sits right after the title, else it is the first one anywhere (taken out of
// the .md); none gives size S and the lane's kind, with a note. A line it cannot map stays in the .md and adds a note.
export function fromText(id: string, lane: Lane, text: string, titles: Map<string, string>): Converted | Refused {
  const title = titleOf(text)
  if (title === '') return refused(`${id}: no bold title`)
  const afterTitle = text.replace(new RegExp('^\\s*(?:- |\\d+\\. )?\\*\\*[\\s\\S]*?\\S\\*\\*'), '')
  const notes: string[] = []
  const first = new RegExp('^\\s*' + TAG.source).exec(afterTitle)         // the tag sits right after the title
  const later = first ? null : TAG.exec(afterTitle)                        // else the first one anywhere
  let rest = first ? afterTitle.slice(first[0].length) : afterTitle
  if (later) rest = afterTitle.slice(0, later.index).replace(/ $/, '') + afterTitle.slice(later.index + later[0].length)
  const tag = first ?? later
  const kind = tag?.[2] ?? KIND_OF[lane]
  if (!tag) notes.push(`${id}: no tag, made S · ${kind}`)
  const rec: Record<string, unknown> = { id, title, size: tag?.[1] ?? 'S', kind, lane, content: [`items/${id}.md`] }
  const lists: Record<string, string[]> = { confirmed: [], waits: [], needs: [] }
  let toLater = false
  let queuedAgain = false
  const set = (key: string, value: unknown) => {      // a one-value field: the first line wins
    if (rec[key] !== undefined) return false
    rec[key] = value
    return true
  }
  const move = (line: string): boolean => {           // true when the line went into a field
    let m: RegExpExecArray | null
    if ((m = new RegExp(`^Queued:\\s*(${WHEN})`).exec(line))) {
      if (rec.queued !== undefined) queuedAgain = true
      return set('queued', m[1])
    }
    if (/^Pinned:\s*first\b/.test(line)) return set('pinned', true)
    if ((m = /^Retry alone:\s*(\S.*)$/.exec(line))) return set('retry', m[1]!.trim())
    if (/^(?:Pinned|Placed):\s*last\b/.test(line)) return (toLater = true)
    if ((m = /^Pinned:\s*(?:right )?after\s+"(.*)$/.exec(line))) {
      const named = [...m[1]!.matchAll(/"/g)].map((q) => titles.get(noDots(m![1]!.slice(0, q.index)))).find((x) => x !== undefined)
      if (named !== undefined) lists.needs!.push(named)
      return named !== undefined
    }
    if ((m = /^Confirmed:\s*(\S.*)$/.exec(line))) {
      return (m[1]!.split('"').length % 2 === 1) && !!lists.confirmed!.push(m[1]!.trim())   // a quote left open wrapped
    }
    if ((m = new RegExp(`^Parked:\\s*(${WHEN}) · (\\S.*)$`).exec(line))) {
      const why = m[2]!.trim()
      return why.startsWith('cut: ') ? set('cut', { at: m[1], why: why.slice(5) }) : set('parked', { at: m[1], why })
    }
    if ((m = /^(?:Done|Shipped):(.*)$/.exec(line))) {
      const sha = m[1]!.split(/[^0-9a-zA-Z]+/).find(isSha)
      const version = /\bv\d+\.\d+\.\d+\b/.exec(m[1]!)?.[0]
      return (sha !== undefined || version !== undefined) && set('done', { ...(sha && { sha }), ...(version && { version }) })
    }
    if ((m = /^(?:Needs|Waits):\s*item\s+(\S+)\s+done\b/.exec(line))) return !!lists.needs!.push(m[1]!)
    if ((m = /^Waits:\s*(\S.*)$/.exec(line))) return !!lists.waits!.push(m[1]!.trim())
    if ((m = /^Valuable:\s*(\S.*)$/.exec(line))) return set('valuable', m[1]!.trim())
    return false
  }
  const kept = rest.split('\n').filter((line) => {
    const name = /^\s*(Queued|Pinned|Placed|Confirmed|Parked|Done|Shipped|Needs|Waits|Valuable|Retry alone):/.exec(line)?.[1]
    queuedAgain = false
    if (name === undefined) return true
    if (move(line.trim())) return false
    if (!(name === 'Queued' && queuedAgain)) notes.push(`${id}: cannot map the line "${line.trim()}"`)
    return true
  })
  for (const [key, got] of Object.entries(lists)) if (got.length > 0) rec[key] = got
  filled(rec)
  const bad = fault(rec)
  if (bad !== null) return refused(`${id}: ${bad}`)
  return isItem(rec) ? { item: rec, md: kept.join('\n').trim() + '\n', later: toLater && !rec.done, notes } : refused(`${id}: not an item`)
}

// The lines of what does not fit: an .md under items/ (<mds>: their paths) no item names, a content path with no .md,
// an id in two folders. <found>: each item with its path under dev/queue.
export function orphans(found: { rel: string; item: Item }[], mds: string[]): string[] {
  const out: string[] = []
  const where = new Map<string, string[]>()
  const named = new Set<string>()
  for (const { rel, item } of found) {
    where.set(item.id, [...(where.get(item.id) ?? []), rel])
    for (const path of [...item.content, ...item.steps.flatMap((s) => s.content ?? [])]) {
      named.add(path)
      if (!mds.includes(path)) out.push(`${rel}: content "${path}" has no file`)
    }
  }
  for (const [id, rels] of where) if (rels.length > 1) out.push(`id "${id}" is in ${rels.join(' and ')}`)
  for (const md of mds) if (!named.has(md)) out.push(`${md}: no item names it`)
  return out
}
