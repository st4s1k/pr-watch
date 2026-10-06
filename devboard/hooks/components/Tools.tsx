// The dev tools' Queue: their own list (work.md, built by hand, never through PR Watch's queue), four at a time; the
// item being built first (state/tools-flight.json), its stages on their In flight card. In the Dev tools fold
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps } from './QueueList.tsx'

export function Tools({ data, ...list }: ListProps & { data: BoardData }) {
  return <QueueList list="tools" title="Queue" items={LISTS.tools.items(data)} empty="work.md's queue is empty." {...list} />
}
