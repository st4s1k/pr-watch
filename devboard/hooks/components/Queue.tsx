// Queue: the runner's queue as it works it, as many at a time as its dropdown says (4 at first), the item it builds first
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps, type PickProps } from './QueueList.tsx'

export function Queue({ data, ...list }: ListProps & PickProps & { data: BoardData }) {
  return <QueueList list="queue" title="Queue" items={LISTS.queue.items(data)} empty="The queue is empty." {...list} />
}
