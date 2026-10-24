// The items of a WORK.md list ("- **Title.** Text" or "1. **Title.** Text"): each item's title as written (its bold
// words) and what it asks: the last sentence of its text that ends in "?", else its first sentence. For /progress's
// "Needs your answer" (specs/progress-format.txt): what waits under "## Waiting for the maintainer".
import type { Parked } from '../model.ts'
import { splitLines } from './io.ts'
import { BULLETED } from './items.ts'
import { BOLD } from './text.ts'

const ENTRY = new RegExp(String.raw`^(?:- |\d+\. )${BOLD}\s*(.*)$`)

// The question in an item's text, its *(size · kind)* tag left out
function asks(text: string) {
  const sentences = text.replace(/\*\(\w+ · \w+\)\*/g, '').split(/(?<=[.?!])\s+/).map((s) => s.trim()).filter(Boolean)
  return [...sentences].reverse().find((s) => s.endsWith('?')) ?? sentences[0] ?? ''
}

// The lines of each item of a list's body: its first line and the indented ones that go on with it
function blocksIn(body: string): string[][] {
  const blocks: string[][] = []
  let open = false                                  // the next indented line goes on with the last item's text
  for (const l of splitLines(body)) {
    const starts = BULLETED.test(l)
    const more: boolean = open && /^\s+\S/.test(l)
    if (starts) blocks.push([l])
    else if (more) blocks[blocks.length - 1]!.push(l.trim())
    open = starts || more
  }
  return blocks
}

// The items of a list's body, each with its question and the rest of its entry (`text`: what the lanes' Parked part reads)
export function itemsIn(body: string): Parked[] {
  return blocksIn(body).map((b) => ENTRY.exec(b.join(' '))).filter((m) => m !== null)
    .map((m) => ({ title: m[1]!, question: asks(m[2]!), text: m[2]! }))
}
