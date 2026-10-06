// Next up: the runner's queue, four at a time
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps } from './QueueList.tsx'

export function NextUp({ data, ...list }: ListProps & { data: BoardData }) {
  return <QueueList list="next" title="Next up" items={LISTS.next.items(data)} count={(data.queue?.count || 0) + ' in the queue'}
    empty="The queue is empty." {...list} />
}
