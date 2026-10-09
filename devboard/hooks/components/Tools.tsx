// The dev tools' Queue: their own list (work.md, never through PR Watch's queue), as many at a time as its dropdown
// says (at first "fit": as tall as their In flight card beside it, ToolsFold.tsx); the item being built first
// (state/tools-flight.json), its stages on their In flight card. In the Dev tools fold
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps, type PickProps } from './QueueList.tsx'

export function Tools({ data, ...list }: ListProps & PickProps & { data: BoardData }) {
  return <QueueList list="tools" title="Queue" items={LISTS.tools.items(data)} empty="work.md's queue is empty." {...list} />
}
