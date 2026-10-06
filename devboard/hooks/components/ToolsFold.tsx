// The dev tools, in one fold at the very bottom of the board, below Sessions and the log (the maintainer: "hide all
// the tool stuff ... into a spoiler", "tools should be at the bottom, below sessions"): folded, one line, what is built
// now and how many wait ("DEV TOOLS  building: Watch as its own card… · 3 waiting  [ Show ]"); open, their In flight
// beside their Queue, each ending at its own height (narrow: one over the other), named as the PR Watch cards above
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { Beside, BoardLine, Stack } from '../ui/layers.tsx'
import { type ListProps } from './QueueList.tsx'
import { Tools } from './Tools.tsx'
import { ToolsFlight } from './ToolsFlight.tsx'

type ToolsFoldProps = { data: BoardData; width: number; wide: boolean; open: boolean; onFold: () => void; list: Omit<ListProps, 'width'> }

// What the tools item in flight is doing, in a word
export const STAGE_WORDS: Record<string, string> = { build: 'building', check: 'checking', merge: 'waits to merge', live: 'waits to go live', done: 'live' }

export function ToolsFold({ data: d, width, wide, open, onFold, list }: ToolsFoldProps) {
  const f = d.tools?.flight
  const waiting = LISTS.tools.items(d).filter((i) => !i.building).length
  const head = <BoardLine key="tools-fold" width={width} buttons={[{ key: 'tools-fold-b', label: open ? 'Hide' : 'Show', onPress: onFold }]}
    segs={[{ t: 'DEV TOOLS', d: true, b: true }, { t: '  ' }, ...(f ? [{ t: (STAGE_WORDS[f.stage] || f.stage) + ': ', c: 'inactive' as const }, { t: f.item }]
      : [{ t: 'nothing builds', c: 'inactive' as const }]), { t: ' · ' + waiting + ' waiting', c: 'inactive' }]} />
  const half = Math.floor((width - 1) / 2)
  return (
    <Stack key="tools-all" width={width}>
      {head}
      {!open ? null : wide ? <Beside key="row-tools" gap={1}>
        <Stack key="tools-left" width={half}><ToolsFlight data={d} width={half} /></Stack>
        <Stack key="tools-right" width={width - 1 - half}><Tools data={d} width={width - 1 - half} {...list} /></Stack>
      </Beside>
        : [<ToolsFlight data={d} width={width} />, <Tools data={d} width={width} {...list} />]}
    </Stack>
  )
}
