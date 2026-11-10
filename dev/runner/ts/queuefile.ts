// An item's text: its title, its tag, its Queued line (the queue is a folder of item files, queuedir.mjs; the numbered
// lists of WORK.md are gone). An item is a block of lines: "N. **title** ..." and the lines after it. The maintainer,
// 2026-10-06: "I want a separate queue for the bugs, given that we have a separate runner for them".
//
//   title(block)          an item's bold title, a title that runs onto the next line read whole; throws when it never closes
//   blockOf(itemText)     an inbox item's text as a block (numbered 0, lines after the first indented by 3)
// What queue-add checks of a text (unreadable, unconfirmed, ...) is Rust's: board-window/src/queue/checks.rs.

export type Block = string[]

export const TAG = /\*\((S|M|L|XL) · ([a-z-]+)\)\*/
// a bold title: its closing ** never follows a space, as in Markdown (2026-10-15: the title 'begins with "- **" is
// queued' was cut at its own "- **", and the runner built it twice)
export const BOLD = '\\*\\*(.*?\\S)\\*\\*'

// Its first <n> characters, as Python's [:n] counts them (a character beyond the BMP is one)
export const cut = (text: string, n: number) => [...text].slice(0, n).join('')

// An item's bold title, one that runs onto its next lines too (2026-10-07: "**A push of locally read work … read
// again.**" wrapped, and the item was never queued); throws when it never closes
export function title(block: Block): string {
  const m = new RegExp('^(?:\\d+\\.|-) ' + BOLD).exec(block.map((line) => line.trim()).join(' '))
  if (!m) throw new Error('no bold title')
  return m[1]!
}

// <itemText> with the "- " before its bold title dropped: on 2026-10-15 11:07 four approved tools items were refused
// only because their first line began "- **", as a queue line does
const unbulleted = (itemText: string) => itemText.replace(/^(\s*)- (?=\*\*)/, '$1')

// An inbox item's text as a block (numbered 0, lines after the first indented by 3)
export function blockOf(itemText: string): Block {
  const lines = unbulleted(itemText).replace(/\n+$/, '').split('\n')
  return ['0. ' + lines[0], ...lines.slice(1).map((line) => '   ' + line.trim())]
}
