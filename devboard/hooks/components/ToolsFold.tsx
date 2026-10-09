// The dev tools, in one fold at the very bottom of the board, below Sessions and the log (the maintainer: "hide all
// the tool stuff ... into a spoiler", "tools should be at the bottom, below sessions"): folded, one line, what is built
// now and how many wait ("DEV TOOLS  building: Watch as its own card…    1 parked · 3 waiting  [ Show ]", the counts at
// the edge, the title cut first; "devboard updated to 1.6.0" first, after the board loaded a newer version, until the
// read after the next); open, their In flight
// beside their Queue, each ending at its own height (narrow: one over the other), named as the PR Watch cards above.
// The Queue at "fit" shows as many items as the In flight card beside it is tall, less its title line, never fewer than
// 4 (fit.ts; the maintainer, 2026-10-09: "why doesn't queue occupy maximum available height?"); narrow, 4.
// All of it in one card ("would be nice to have the spoiler in a card"): a plain Card, not a BoardCard, so it lays no
// hit layer over the cards inside it; its Stack's lies under them, for its border
import type { BoardData } from '../model.ts'
import { besideRows } from '../fit.ts'
import { asNode } from '../layout.ts'
import { LISTS } from '../lists.ts'
import { Card, inside } from '../ui/Card.tsx'
import { Beside, BoardLine, Stack } from '../ui/layers.tsx'
import { type ListProps, type PickProps } from './QueueList.tsx'
import { Tools } from './Tools.tsx'
import { ToolsFlight } from './ToolsFlight.tsx'

type ToolsFoldProps = { data: BoardData; width: number; wide: boolean; open: boolean; onFold: () => void; list: Omit<ListProps, 'width'> & PickProps
  updated?: string; onPause: () => void }

// What the tools item in flight is doing, in a word
export const STAGE_WORDS: Record<string, string> = { build: 'building', check: 'checking', merge: 'waits to merge', live: 'waits to go live', done: 'live' }

export function ToolsFold({ data: d, width, wide, open, onFold, list, updated, onPause }: ToolsFoldProps) {
  const f = d.tools?.flight
  const waiting = LISTS.tools.items(d).filter((i) => !i.building).length
  const parked = d.tools?.waiting?.length || 0
  const iw = inside(width)
  const head = <BoardLine key="tools-fold" width={iw} buttons={[{ key: 'tools-fold-b', label: open ? 'Hide' : 'Show', onPress: onFold }]}
    segs={[{ t: 'DEV TOOLS', d: true, b: true }, { t: '  ' },
      ...(updated ? [{ t: 'devboard updated to ' + updated, c: 'success' as const }, { t: ' · ', c: 'inactive' as const }] : []),
      ...(f ? [{ t: (STAGE_WORDS[f.stage] || f.stage) + ': ', c: 'inactive' as const }, { t: f.item }] : [{ t: 'nothing builds', c: 'inactive' as const }])]}
    right={[...(parked ? [{ t: parked + ' parked', c: 'warning' as const }, { t: ' · ', c: 'inactive' as const }] : []), { t: waiting + ' waiting', c: 'inactive' }]} />
  return (
    <Stack key="tools-all" width={width}>
      <Card key="tools-card" width={width}>
        {head}
        {open ? body(d, iw, wide, list, onPause) : null}
      </Card>
    </Stack>
  )
}

// Open: In flight beside the Queue, the Queue at "fit" as tall as In flight; narrow, one over the other
function body(d: BoardData, iw: number, wide: boolean, list: ToolsFoldProps['list'], onPause: () => void) {
  if (!wide) return [<ToolsFlight data={d} width={iw} onPause={onPause} />, <Tools data={d} width={iw} {...list} />]
  const half = Math.floor((iw - 1) / 2)
  const flight = <ToolsFlight data={d} width={half} onPause={onPause} />
  return (
    <Beside key="row-tools" gap={1}>
      <Stack key="tools-left" width={half}>{flight}</Stack>
      <Stack key="tools-right" width={iw - 1 - half}><Tools data={d} width={iw - 1 - half} fit={besideRows(asNode(flight))} {...list} /></Stack>
    </Beside>
  )
}
