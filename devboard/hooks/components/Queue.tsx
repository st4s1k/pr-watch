// Queue: the runner's queue as it works it, four at a time, the item it builds first
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps } from './QueueList.tsx'

export function Queue({ data, ...list }: ListProps & { data: BoardData }) {
  return <QueueList list="queue" title="Queue" items={LISTS.queue.items(data)} empty="The queue is empty." {...list} />
}
