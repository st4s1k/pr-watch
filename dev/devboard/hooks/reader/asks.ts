// The daily groom's questions, only while their item is still somewhere (seen 2026-10-07 17:54: /progress and the
// board still asked "drop it?" about two bugs the maintainer had dropped by hand at 16:11). An ask whose item is in no
// list any more (the Queue, the Bugs, Waiting, the inboxes, the tools' queue) is not shown; the next groom starts its
// record afresh (runner/groom.py begin), so it is gone from state/groom.json then too.
import type { Groom } from '../model.ts'
import { blocks, BULLETED, itemOf } from './items.ts'
import { BOLD, plain } from './text.ts'

// Every item's bold title in a list's body, its tag right after it or not (as runner/queuefile.py reads them)
export const titlesIn = (body: string) => blocks(body, BULLETED).map(itemOf).filter((i) => i !== null).map((i) => i.title)

// An inbox item's title: the first bold words of its file
export const inboxTitle = (text: string) => plain(new RegExp(BOLD).exec(text)?.[1] ?? '')

// <groom> with only the asks whose item is one of <titles>: by its full title, or the title start it was asked by
export function stillAsked(groom: Groom | null, titles: string[]): Groom | null {
  if (!groom) return null
  const there = titles.map(plain)
  const listed = (asked: string) => !!plain(asked) && there.some((t) => t.startsWith(plain(asked)))
  return { ...groom, asks: groom.asks.filter((a) => listed(a.title)) }
}
