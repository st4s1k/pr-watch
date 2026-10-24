// What a lane's Done and Parked share for the whole title on hover (the maintainer, 2026-10-25: "new parked and done don't
// show full text on hover in devboard"; a queue's: QueueList.tsx): the row under the pointer draws its title whole, wrapped
// in the room its line leaves, the rest under it indented; away, one line cut with …. Their hit layer is parkedhit.tsx,
// keyed as the list card's (input.ts knows the list by it).
import { wrap, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { LAYER } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import type { ParkedHitRow } from '../parkedhit.tsx'

// The row's title lines: one while it is not the hovered, else its title wrapped to `room`
export const titleLines = (title: string, room: number, hover?: string) => (title === hover ? wrap(title, Math.max(1, room)) : [title])

// The row's lines: the first `lead` + the title's first line + `right`; the lines after it under the title
export function openRow(key: string, iw: number, lead: TextSeg[], indent: number, lines: string[], right: TextSeg[]) {
  const [first = '', ...more] = lines
  return [<Line key={key} width={iw} segs={[...lead, { t: first }]} right={right} />,
    ...more.map((t, m) => <Line key={key + '-' + m} width={iw} segs={[{ t: ' '.repeat(indent) }, { t }]} />)]
}

// The hit layer over the rows shown: each row, and a row for each line after its first
export function hitLayer(list: string, rows: ParkedHitRow[], hover?: string) {
  const { Box, Client } = drawing().el
  return (
    <Box key={LAYER + list} position="absolute" top={0} left={0} right={0} bottom={0}>
      <Client key={'hit-' + list} module="../parkedhit.tsx" props={{ rows, ...(hover ? { hover } : {}) }} width="100%" height="100%" />
    </Box>
  )
}
