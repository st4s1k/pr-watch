// A lane's Parked, last in the lane (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover from
// queue somehow)"; the look: mockups/board-lane-sections/mock.txt): each parked item its day and time ("10-24 09:12"),
// its title and why (the runner's park its words, "parked by you" for a Park), newest first, on the one list card
// (ui/List.tsx). The row under the pointer ends with [ Unpark ] when its text is kept (reader/lanepark.ts: an entry by
// hand has none); a click there puts it back (parkedhit.tsx, parkio.ts). An empty Parked is not drawn: the lane's heading
// says "0 parked".
import type { LaneDef } from '../lanes.ts'
import { LISTS } from '../lists.ts'
import type { BoardData } from '../model.ts'
import { CLICK, UNPARK } from '../parkwords.ts'
import type { ParkedRow } from '../reader/lanepark.ts'
import { cut, pad, width as textWidth, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import type { ParkedHitRow } from '../parkedhit.tsx'
import { hitLayer, openRow, titleLines } from './rowhover.tsx'

type ParkedProps = ListProps & PickProps & { lane: LaneDef; data: BoardData; hover?: string }

const DAY = 11                                              // "10-24 09:12"

// The column of the whys: the longest, at most a third of the room the day and the button leave
const whyWidth = (rows: ParkedRow[], iw: number) =>
  Math.min(Math.max(0, ...rows.map((r) => textWidth(r.why))), Math.max(10, Math.floor((iw - DAY - CLICK - 4) / 3)))

export function Parked({ lane, data: d, hover, ...card }: ParkedProps) {
  const { list } = lane.parked
  const all = LISTS[list].items(d)
  if (!all.length) return null
  const iw = inside(card.width)
  const whyW = whyWidth(all, iw)
  const said = String(all.length)
  const short = LISTS[list].up.replace(/-up$/, '')          // its rows' keys: "tp0" for the tools'
  const room = iw - DAY - 2 - whyW - 2 - textWidth(UNPARK) - 1                                // the title's, at the first line
  const lines = (x: ParkedRow) => titleLines(x.title, room, hover)
  const row = (x: ParkedRow, _: number, k: number) => {
    const button: TextSeg = x.file && x.title === hover ? { t: UNPARK, c: 'permission' } : { t: ' '.repeat(textWidth(UNPARK)) }
    return openRow(short + k, iw, [{ t: pad(x.day, DAY) + '  ', d: true }], DAY + 2, lines(x),
      [{ t: pad(cut(x.why, whyW), whyW), c: 'inactive' }, { t: '  ' }, button])
  }
  return <List list={list} title="Parked" items={all} empty="" words={(range) => [[said, range].filter(Boolean).join(' · ')]}
    status={[{ t: said, c: 'warning' }]} lead={[{ t: said, c: 'warning' }]} row={row} {...card}
    hit={(shown) => hitLayer(list, shown.flatMap((x): ParkedHitRow[] => lines(x).map((_, m) =>
      ({ title: x.title, ...(x.file ? { unpark: true as const } : {}), ...(m ? { more: true as const } : {}) }))), hover)} />
}
