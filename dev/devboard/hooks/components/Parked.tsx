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
import { drawing } from '../ui/context.ts'
import { LAYER } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import type { ParkedHitRow } from '../parkedhit.tsx'

type ParkedProps = ListProps & PickProps & { lane: LaneDef; data: BoardData; hover?: string }

const DAY = 11                                              // "10-24 09:12"

// The column of the whys: the longest, at most a third of the room the day and the button leave
const whyWidth = (rows: ParkedRow[], iw: number) =>
  Math.min(Math.max(0, ...rows.map((r) => textWidth(r.why))), Math.max(10, Math.floor((iw - DAY - CLICK - 4) / 3)))

// The parked part's own hit layer over its rows (parkedhit.tsx), keyed as the list card's (input.ts knows the list by it)
function hitLayer(list: string, rows: ParkedHitRow[], hover?: string) {
  const { Box, Client } = drawing().el
  return (
    <Box key={LAYER + list} position="absolute" top={0} left={0} right={0} bottom={0}>
      <Client key={'hit-' + list} module="../parkedhit.tsx" props={{ rows, ...(hover ? { hover } : {}) }} width="100%" height="100%" />
    </Box>
  )
}

export function Parked({ lane, data: d, hover, ...card }: ParkedProps) {
  const { list } = lane.parked
  const all = LISTS[list].items(d)
  if (!all.length) return null
  const iw = inside(card.width)
  const whyW = whyWidth(all, iw)
  const said = String(all.length)
  const short = LISTS[list].up.replace(/-up$/, '')          // its rows' keys: "tp0" for the tools'
  const row = (x: ParkedRow, _: number, k: number) => {
    const button: TextSeg = x.file && x.title === hover ? { t: UNPARK, c: 'permission' } : { t: ' '.repeat(textWidth(UNPARK)) }
    return <Line key={short + k} width={iw} segs={[{ t: pad(x.day, DAY) + '  ', d: true }, { t: x.title }]}
      right={[{ t: pad(cut(x.why, whyW), whyW), c: 'inactive' }, { t: '  ' }, button]} />
  }
  return <List list={list} title="Parked" items={all} empty="" words={(range) => [[said, range].filter(Boolean).join(' · ')]}
    status={[{ t: said, c: 'warning' }]} row={row} {...card}
    hit={(shown) => hitLayer(list, shown.map((x) => ({ title: x.title, ...(x.file ? { unpark: true as const } : {}) })), hover)} />
}
