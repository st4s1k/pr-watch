// WORK.md's two numbered lists, for the runner's parts: the Bugs (worked by the bug runner, tmux pr-watch-bugs) and the
// Queue (the feature runner); and its "Waiting for the maintainer" list ("waiting", "- **title** ..." items). The
// maintainer, 2026-10-06: "I want a separate queue for the bugs, given that we have a separate runner for them". An
// item is a block: "N. **title** ..." and its following lines; a list ends at the next "## " header. The tools'
// work.md has a Queue the same.
//
//   laneOf(text)          "bugs" for an item tagged *(<size> · bug)*, else "queue" (its tag wherever it sits: a long
//                         title puts it on the item's second line)
//   read(text, lane)      { head, intro, items, tail }; items are lists of lines
//   readable(block)       an item's bold title, "" when it never closes
//   without(intro, items, block)   the list with one item out, the lines glued under it kept
//   write(head, intro, items, tail, lane)   the text with the list renumbered (a waiting list keeps its "- ")
//   numbered(text, lane)  the text with each item of that list written as a bullet numbered, and their titles
//   ensureBugs(text)      the text with an empty Bugs list before the Queue when it has none
//   unbulleted(itemText)  an inbox item with the "- " before its bold title dropped, as a queue line begins
//   unreadable(itemText)  why an inbox item cannot be queued (its bold title not first), or null
//   unconfirmed(text)     a visible or behavioural item with no Confirmed: line (queue-add refuses it)
//   insert(text, position, itemText) / remove(text, starts, exact)   the text with one item put in, or some dropped;
//                         each throws NotApplied with why (queue-insert, queue-remove, inbox-apply, ship: exact, the
//                         whole title)
//   find(text, start, exact)   the text of the item remove(text, [start], exact) drops, "" when none (ship's look check)
//
// The order of a list is the groom's (the queue rule, Pinned items), for the runner and queue-add alike.

export type Lane = 'queue' | 'bugs' | 'waiting'
export type Block = string[]
export type Read = { head: string; intro: string[]; items: Block[]; tail: string }

export const MARK: Record<Lane, string> = { queue: '## Queue (in order)\n', bugs: '## Bugs (in order)\n',
  waiting: '## Waiting for the maintainer\n' }
export const DROPS: Lane[] = ['bugs', 'queue', 'waiting']   // the lists remove() and find() look in
export const BUGS_INTRO = '\nWorked by the bug runner (tmux pr-watch-bugs) beside the Queue\'s runner: the tests job\'s ' +
  'failures and the maintainer\'s bug\nreports. Order: size ascending; a new item goes after the ones of its size.\n'
export const ITEM = /^\d+\. \*\*/
// the waiting list's items: bullets, or numbered by hand (the board's reader/parked.ts takes both; two numbered ones
// held 15 inbox files, 2026-10-10)
export const BULLET = /^(?:- |\d+\. )\*\*/
const LOOSE = /^[-*] \*\*/                           // a Queue or Bugs item written as a bullet: "- **title** ..."
export const TAG = /\*\((S|M|L|XL) · (\w+)\)\*/
export const QUEUED = /^\s*Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})/m   // an item's "Queued: <local time>" line
// a bold title: its closing ** never follows a space, as in Markdown (2026-10-15: the title 'begins with "- **" is
// queued' was cut at its own "- **", and the runner built it twice)
export const BOLD = '\\*\\*(.*?\\S)\\*\\*'

// Its first <n> characters, as Python's [:n] counts them (a character beyond the BMP is one)
export const cut = (text: string, n: number) => [...text].slice(0, n).join('')

const blank = (line: string) => !line.trim()

export const laneOf = (text: string): Lane => (TAG.exec(text)?.[2] === 'bug' ? 'bugs' : 'queue')

export function ensureBugs(text: string): string {
  if (text.includes(MARK.bugs)) return text
  const at = text.indexOf(MARK.queue)
  if (at < 0) throw new Error('substring not found: ' + MARK.queue.trim())
  return text.slice(0, at) + MARK.bugs + BUGS_INTRO + '\n' + text.slice(at)
}

// Where the list <lane> begins (after its header) and ends (at the next "## " header) in <text>
export function bounds(text: string, lane: Lane): [number, number] {
  const at = text.indexOf(MARK[lane])
  if (at < 0) throw new Error('substring not found: ' + MARK[lane].trim())
  const start = at + MARK[lane].length
  const end = text.indexOf('\n## ', start)
  return [start, end < 0 ? text.length : end]
}

export function read(text: string, lane: Lane): Read {
  const [start, end] = bounds(text, lane)
  const intro: string[] = []
  const items: Block[] = []
  let cur: Block | null = null
  const starts = lane === 'waiting' ? BULLET : ITEM
  for (const line of text.slice(start, end).split('\n')) {
    if (starts.test(line)) {
      cur = [line]
      items.push(cur)
    } else if (cur) cur.push(line)
    else intro.push(line)
  }
  return { head: text.slice(0, start), intro, items, tail: text.slice(end) }
}

export function write(head: string, intro: string[], items: Block[], tail: string, lane: Lane | null = null): string {
  const out: string[] = []
  items.forEach((block, i) => {
    const n = i + 1
    const first = (block[0] ?? '').replace(/^\d+\./, `${n}.`)
    if (lane === 'waiting') {                        // bullets; numbered ones kept in step
      out.push(first, ...block.slice(1))
      return
    }
    const pad = ' '.repeat(String(n).length + 2)
    out.push(first, ...block.slice(1).map((line) => (blank(line) ? line : line.replace(/^ {3,4}/, pad))))
  })
  let body = [...intro, ...out].join('\n')
  if (items.length && !body.endsWith('\n')) body += '\n'
  return head + body + tail
}

// <text> with each item of the list <lane> written as a bullet ("- **title** ...", its next lines indented by 2)
// numbered like the others ("0. **title** ...", renumbered by write), and the titles it numbered. On 2026-10-08 six
// tools items queued as bullets waited six hours: the tools runner read only numbered items and said its queue was
// empty. A bullet whose bold title never closes stays as it is (the tools runner names it in queue.log)
export function numbered(text: string, lane: Lane): { text: string; titles: string[] } {
  if (!text.includes(MARK[lane])) return { text, titles: [] }
  const [start, end] = bounds(text, lane)
  const lines = text.slice(start, end).split('\n')
  const loose: number[][] = []
  let cur: number[] | null = null
  lines.forEach((line, i) => {
    if (LOOSE.test(line)) {
      cur = [i]
      loose.push(cur)
    } else if (cur && (line.startsWith(' ') || blank(line))) cur.push(i)   // its next lines, indented, and the blank ones
    else cur = null
  })
  const titles: string[] = []
  for (const at of loose) {
    const block = ['0. ' + (lines[at[0]!] ?? '').slice(2), ...at.slice(1).map((i) => (lines[i] ?? '').replace(/^ {2}(?=\S)/, '   '))]
    if (!readable(block)) continue                   // its bold title never closes
    titles.push(title(block))
    at.forEach((i, k) => { lines[i] = block[k]! })
  }
  return { text: text.slice(0, start) + lines.join('\n') + text.slice(end), titles }
}

// An item's bold title, one that runs onto its next lines too (2026-10-07: "**A push of locally read work … read
// again.**" wrapped, and queue-insert died on it at the restart, its item never queued); throws when it never closes
export function title(block: Block): string {
  const m = new RegExp('^(?:\\d+\\.|-) ' + BOLD).exec(block.map((line) => line.trim()).join(' '))
  if (!m) throw new Error('no bold title')
  return m[1]!
}

// An item's bold title, or "" when it never closes (the runner cannot read that item)
export function readable(block: Block): string {
  try {
    return title(block)
  } catch {
    return ''
  }
}

// True for a line not indented and not blank: in a list, where an item begins
export const outside = (line: string) => !blank(line) && !line.startsWith(' ') && !line.startsWith('\t')

// The blank lines that end the list, taken off its last item (to put back at its end after a change)
export function closing(items: Block[]): string[] {
  const trail: string[] = []
  for (let last = items.at(-1); last && last.length > 1 && blank(last.at(-1)!); last = items.at(-1)) trail.unshift(last.pop()!)
  return trail
}

// (intro, items) with <block> out of the list. The blank lines that end the list stay at its end. The lines glued
// under it that are not indented (another item, one the runner cannot read) stay in the list, under the item before:
// else that other item would leave with the one done
export function without(intro: string[], items: Block[], block: Block): { intro: string[]; items: Block[] } {
  const trail = closing(items)
  let cut = block.findIndex((line, i) => i > 0 && outside(line))
  if (cut < 0) cut = block.length
  const glued = block.splice(cut)
  const at = items.indexOf(block)
  const kept = [...items.slice(0, at), ...items.slice(at + 1)]
  ;(at ? kept[at - 1]! : intro).push(...glued)
  if (kept.length) kept[kept.length - 1]!.push(...trail)
  else if (glued.length) intro.push(...trail)
  return { intro, items: kept }
}

// <itemText> with the "- " before its bold title dropped: on 2026-10-15 11:07 four approved tools items were refused
// only because their first line began "- **", as a queue line does
export const unbulleted = (itemText: string) => itemText.replace(/^(\s*)- (?=\*\*)/, '$1')

// An inbox item's text as a block (numbered 0, lines after the first indented by 3)
export function blockOf(itemText: string): Block {
  const lines = unbulleted(itemText).replace(/\n+$/, '').split('\n')
  return ['0. ' + lines[0], ...lines.slice(1).map((line) => '   ' + line.trim())]
}

// True for an item that changes what the maintainer sees or what runs by itself (not a bug, not a move-out) and carries
// no Confirmed: line (the maintainer, 2026-10-06: "yes" to queue-add refusing it, after four builds were stopped or
// redone in one evening on items queued before the look or behaviour was settled)
export function unconfirmed(text: string): boolean {
  const m = TAG.exec(text)
  if (!m || m[2] === 'bug' || unbulleted(text).trimStart().startsWith('**Move-out:')) return false
  return !text.includes('Confirmed:')
}

// The line queue-insert and the runner's apply leave in queue.log for an unconfirmed item, or ""
export const unconfirmedWarning = (text: string) => (unconfirmed(text)
  ? 'warning: queued without a Confirmed: line (the maintainer\'s yes to its look or behaviour): ' +
    cut(text.split('\n')[0] ?? '', 90) + '\n'
  : '')

// Why an inbox item or removal cannot be applied, in plain words
export class NotApplied extends Error {}

// Why an inbox item cannot be queued, or null: it must begin with its bold title, no number (2026-10-07: two items
// whose first line began "1. **" passed queue-add and failed at the runner's apply)
export function unreadable(itemText: string): string | null {
  const first = unbulleted(itemText).trimStart().split('\n')[0] ?? ''
  if (/^\d+\. /.test(first)) return 'its first line starts with a number; begin it with its bold title (**...**): ' + cut(first, 60)
  if (!first.startsWith('**')) return 'its first line does not begin with its bold title (**...**): ' + cut(first, 60)
  if (!readable(blockOf(itemText.trim()))) return 'its bold title has no closing **: ' + cut(first, 60)
  return null
}

// The text with the item at <position> in its list (the Bugs for a bug, made when missing; else the Queue); <lane>
// names the list for every item (the tools' work.md has its Queue only)
export function insert(text: string, position: number, itemText: string, lane: Lane | null = null):
  { text: string; lane: Lane; items: Block[] } {
  const why = unreadable(itemText)
  if (why) throw new NotApplied(why)
  if (lane === null) {
    lane = laneOf(itemText)
    text = ensureBugs(text)
  }
  const { head, intro, items, tail } = read(text, lane)
  const block = blockOf(itemText.trim())
  if (items.some((b) => (b[0] ?? '').includes(title(block)))) throw new NotApplied('already queued: ' + title(block))
  const at = position - 1
  items.splice(at < 0 ? Math.max(0, items.length + at) : at, 0, block)   // Python's list.insert
  return { text: write(head, intro, items, tail), lane, items }
}

// True for an item whose bold title starts so, or is exactly that when exact
export const hits = (block: Block, start: string, exact = false) =>
  (exact ? readable(block) === start : readable(block).startsWith(start))

// The text without the items whose bold title starts so (is exactly that when exact), from the Bugs, the Queue or
// Waiting for the maintainer; each start must match one item
export function remove(text: string, starts: string[], exact = false): string {
  const found = new Map(starts.map((s) => [s, 0]))
  for (const lane of DROPS) {
    if (!text.includes(MARK[lane])) continue
    const { head, intro, items, tail } = read(text, lane)
    for (const s of starts) found.set(s, found.get(s)! + items.filter((b) => hits(b, s, exact)).length)
    const keep = items.filter((b) => !starts.some((s) => hits(b, s, exact)))
    text = write(head, intro, keep, tail, lane)
  }
  const many = exact ? 'items have that title' : 'items start so'
  const off = [...found].filter(([, n]) => n !== 1).map(([s, n]) => (n === 0 ? `not found: ${s}` : `${n} ${many}: ${s}`))
  if (off.length) throw new NotApplied(off.join('; '))
  return text
}

// The item whose bold title starts so (is exactly that when exact), from the Bugs, the Queue or Waiting for the
// maintainer, its lines as one text; "" when none is there
export function find(text: string, start: string, exact = false): string {
  for (const lane of DROPS) {
    if (!text.includes(MARK[lane])) continue
    const block = read(text, lane).items.find((b) => hits(b, start, exact))
    if (block) return block.join('\n')
  }
  return ''
}
