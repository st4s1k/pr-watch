// An item file's title, size and kind (inboxItem) as runner/ts/queuefile.ts reads them, so the board lists what the
// runners build (2026-10-13: three tools items whose title ran onto a second line were missing from the board, while
// the runner read all five). An item's lines are read as one: its bold title may run onto the next lines, and its
// *(size · kind)* tag may sit after any space.
import { splitLines } from './io.ts'
import { BOLD, plain } from './text.ts'

export type Item = { title: string; size: string; kind: string }

const TITLE = new RegExp(String.raw`^(?:\d+\.|-) ` + BOLD)  // its bold title (queuefile.title)
export const TAG = /\*\((S|M|L|XL) · ([a-z-]+)\)\*/              // its first tag, wherever it sits (queuefile.TAG)

// Lines read as one line
const oneLine = (lines: string[]) => lines.map((l) => l.trim()).filter(Boolean).join(' ')

// An item's title, size and kind from its text read as one line ("" for a tag it lacks); null when its bold title
// never closes (the runner cannot read that item either)
export function itemOf(text: string): Item | null {
  const m = TITLE.exec(text)
  if (!m) return null
  const tag = TAG.exec(text)
  return { title: plain(m[1]!), size: tag?.[1] ?? '', kind: tag?.[2] ?? '' }
}

// The same title, however its spaces fall
export const sameTitle = (a: string, b: string) => flat(a) === flat(b)
const flat = (t: string) => plain(t.replace(/`|\*\*/g, '')).trim().replace(/\s+/g, ' ')   // no backticks, ** or end dots, one space

// An inbox item (its bold title first, no number; a "- " before it dropped) as the runner puts it in a list
// (queuefile.block_of), or null
export const inboxItem = (text: string) => itemOf('0. ' + oneLine(splitLines(text)).replace(/^- (?=\*\*)/, ''))
