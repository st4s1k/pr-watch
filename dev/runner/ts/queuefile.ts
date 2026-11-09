// An item's text: its title, its tag, its Queued line (the queue is a folder of item files, queuedir.mjs; the numbered
// lists of WORK.md are gone). An item is a block of lines: "N. **title** ..." and the lines after it. The maintainer,
// 2026-10-06: "I want a separate queue for the bugs, given that we have a separate runner for them".
//
//   laneOf(text)          "bugs" for an item tagged *(<size> · bug)*, else "queue" (its tag wherever it sits: a long
//                         title puts it on the item's second line)
//   title(block)          an item's bold title, a title that runs onto the next line read whole; throws when it never closes
//   readable(block)       an item's bold title, "" when it never closes
//   unbulleted(itemText)  an inbox item with the "- " before its bold title dropped
//   blockOf(itemText)     an inbox item's text as a block (numbered 0, lines after the first indented by 3)
//   unreadable(itemText)  why an inbox item cannot be queued (its bold title not first), or null
//   unconfirmed(text)     a visible or behavioural item with no Confirmed: line (queue-add refuses it)

export type Lane = 'queue' | 'bugs'
export type Block = string[]

export const TAG = /\*\((S|M|L|XL) · ([a-z-]+)\)\*/
export const QUEUED = /^\s*Queued:\s*(\d{4}-\d{2}-\d{2} \d{2}:\d{2})/m   // an item's "Queued: <local time>" line
// a bold title: its closing ** never follows a space, as in Markdown (2026-10-15: the title 'begins with "- **" is
// queued' was cut at its own "- **", and the runner built it twice)
export const BOLD = '\\*\\*(.*?\\S)\\*\\*'

// Its first <n> characters, as Python's [:n] counts them (a character beyond the BMP is one)
export const cut = (text: string, n: number) => [...text].slice(0, n).join('')

export const laneOf = (text: string): Lane => (TAG.exec(text)?.[2] === 'bug' ? 'bugs' : 'queue')

// An item's bold title, one that runs onto its next lines too (2026-10-07: "**A push of locally read work … read
// again.**" wrapped, and the item was never queued); throws when it never closes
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

// <itemText> with the "- " before its bold title dropped: on 2026-10-15 11:07 four approved tools items were refused
// only because their first line began "- **", as a queue line does
export const unbulleted = (itemText: string) => itemText.replace(/^(\s*)- (?=\*\*)/, '$1')

// An inbox item's text as a block (numbered 0, lines after the first indented by 3)
export function blockOf(itemText: string): Block {
  const lines = unbulleted(itemText).replace(/\n+$/, '').split('\n')
  return ['0. ' + lines[0], ...lines.slice(1).map((line) => '   ' + line.trim())]
}

// True for an item that changes what the maintainer sees or what runs by itself (not a bug, a refactor or a move-out) and carries
// no Confirmed: line (the maintainer, 2026-10-06: "yes" to queue-add refusing it, after four builds were stopped or
// redone in one evening on items queued before the look or behaviour was settled)
export function unconfirmed(text: string): boolean {
  const m = TAG.exec(text)
  if (!m || m[2] === 'bug' || m[2] === 'refactor' || unbulleted(text).trimStart().startsWith('**Move-out:')) return false
  return !text.includes('Confirmed:')
}

// Why an inbox item cannot be queued, or null: it must begin with its bold title, no number (2026-10-07: two items
// whose first line began "1. **" passed queue-add and failed at the runner's apply)
export function unreadable(itemText: string): string | null {
  const first = unbulleted(itemText).trimStart().split('\n')[0] ?? ''
  if (/^\d+\. /.test(first)) return 'its first line starts with a number; begin it with its bold title (**...**): ' + cut(first, 60)
  if (!first.startsWith('**')) return 'its first line does not begin with its bold title (**...**): ' + cut(first, 60)
  if (!readable(blockOf(itemText.trim()))) return 'its bold title has no closing **: ' + cut(first, 60)
  return null
}
