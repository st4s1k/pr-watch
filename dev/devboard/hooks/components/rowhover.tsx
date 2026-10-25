// What the cut lines of the board share for the whole text on hover (the maintainer, 2026-10-25: "new parked and done don't
// show full text on hover in devboard"; 2026-10-20: "hovering here doesn't show full text", "I think notifications should use
// the same hover behavior"; a queue's: QueueList.tsx): the row under the pointer draws its text whole, wrapped in the room
// its line leaves, the rest under it indented; away, one line cut with …. Their hit layer is rowhit.tsx: a list card's
// (Done, Parked, Released) keyed as the card's (input.ts knows the list by it), a plain card's built by layers.tsx from the
// CutLines in it.
import { buttonsWidth, segsWidth, width as textWidth, wrap, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { CUT, HitLayer } from '../ui/layers.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import type { HitRow } from '../rowhit.tsx'

// The row's text lines: one while it is not the hovered, else its text wrapped to `room`
export const titleLines = (text: string, room: number, open: boolean) => (open ? wrap(text, Math.max(1, room)) : [text])

// The row's lines: the first `lead` + the title's first line + `right`; the lines after it under the title
export function openRow(key: string, iw: number, lead: TextSeg[], indent: number, lines: string[], right: TextSeg[]) {
  const [first = '', ...more] = lines
  return [<Line key={key} width={iw} segs={[...lead, { t: first }]} right={right} />,
    ...more.map((t, m) => <Line key={key + '-' + m} width={iw} segs={[{ t: ' '.repeat(indent) }, { t }]} />)]
}

type CutProps = { key: string; width: number; lead?: Seg[]; text: TextSeg; right?: Seg[]; buttons?: Press[]; folded?: string }

// A line of a plain card (In flight's title, Errors', Notifications'): `lead`, its `text` cut with … when it does not fit
// (`folded`: its words then, when they are not the text cut), `right` and the buttons at the end. One that fits is a plain
// Line. One that is cut is marked by its key (layers.tsx gives its rows to the card's hit layer): the pointer on it
// draws the whole text, wrapped, the lead and the buttons on its first line
export function CutLine({ key, width, lead = [], text, right, buttons = [], folded }: CutProps) {
  const { Box } = drawing().el
  const room = width - segsWidth(lead) - (right ? segsWidth(right) + 1 : 0) - buttonsWidth(buttons.map((b) => b.label))
  const line = (t: string, first: boolean, k = key) => <Line key={k} width={width} segs={[...(first ? lead : [{ t: ' '.repeat(segsWidth(lead)) }]), { ...text, t }]}
    right={first ? right : undefined} buttons={first ? buttons : []} />
  if (textWidth(text.t) <= room) return line(text.t, true)
  if (drawing().hover?.line !== key) return <Box key={CUT + key} flexDirection="column">{line(folded ?? text.t, true)}</Box>
  return <Box key={CUT + key} flexDirection="column">{wrap(text.t, Math.max(1, room)).map((t, i) => line(t, !i, key + '-' + i))}</Box>
}

// The hit rows of one list row: one for each of its `lines`, the ones after the first marked
export const hitRows = (title: string, lines: string[], extra: Partial<HitRow> = {}): HitRow[] =>
  lines.map((_, m) => ({ title, ...extra, ...(m ? { more: true as const } : {}) }))

// The hit layer over the rows shown of a list card: each row, and a row for each line after its first
export const hitLayer = (list: string, rows: HitRow[], hover?: string) => <HitLayer key={list} rows={rows} hover={hover} />
