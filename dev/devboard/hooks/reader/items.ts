// A WORK.md list's items as runner/ts/queuefile.ts reads them, so the board lists what the runners build (2026-10-13:
// three tools items whose title ran onto a second line were missing from the board, while the runner read all five).
// An item begins at a line "N. **" (a waiting list's "- **" too) and goes on to the next one. Its lines are read as
// one: its bold title may run onto the next lines, and its *(size · kind)* tag may sit after any space.
import { splitLines } from './io.ts'
import { BOLD, plain } from './text.ts'

export type Item = { title: string; size: string; kind: string }

export const NUMBERED = /^\d+\. \*\*/                // the Queue's and the Bugs' items (queuefile.ITEM)
export const BULLETED = /^(?:- |\d+\. )\*\*/         // the waiting list's: bullets, or numbered by hand (queuefile.BULLET)
const TITLE = new RegExp(String.raw`^(?:\d+\.|-) ` + BOLD)  // its bold title (queuefile.title)
export const TAG = /\*\((S|M|L|XL) · (\w+)\)\*/              // its first tag, wherever it sits (queuefile.TAG)

// Lines read as one line
const oneLine = (lines: string[]) => lines.map((l) => l.trim()).filter(Boolean).join(' ')

// Each item's lines, read as one line, in order; the lines before the first item are no item, nor a section's header
// and what follows it
export function blocks(body: string, start: RegExp): string[] {
  const found: string[][] = []
  let item: string[] | null = null
  for (const l of splitLines(body)) {
    if (start.test(l)) found.push((item = [l]))
    else if (l.startsWith('## ')) item = null
    else item?.push(l)
  }
  return found.map(oneLine)
}

// An item's title, size and kind from its text read as one line ("" for a tag it lacks); null when its bold title
// never closes (the runner cannot read that item either)
export function itemOf(text: string): Item | null {
  const m = TITLE.exec(text)
  if (!m) return null
  const tag = TAG.exec(text)
  return { title: plain(m[1]!), size: tag?.[1] ?? '', kind: tag?.[2] ?? '' }
}

// The numbered items of a list's body, the ones the runner can read
export const listed = (body: string): Item[] => blocks(body, NUMBERED).map(itemOf).filter((i) => i !== null)

// The same title, however its spaces fall
export const sameTitle = (a: string, b: string) => plain(a).trim().replace(/\s+/g, ' ') === plain(b).trim().replace(/\s+/g, ' ')

// An item's size and kind in a whole WORK.md text, in whichever list it sits (Done too); null when it has none there
export function tagOf(text: string, title: string) {
  const found = blocks(text, BULLETED).map(itemOf).find((i) => i?.size && sameTitle(i.title, title))
  return found ? { size: found.size, kind: found.kind } : null
}

// An inbox item (its bold title first, no number; a "- " before it dropped) as the runner puts it in a list
// (queuefile.block_of), or null
export const inboxItem = (text: string) => itemOf('0. ' + oneLine(splitLines(text)).replace(/^- (?=\*\*)/, ''))
