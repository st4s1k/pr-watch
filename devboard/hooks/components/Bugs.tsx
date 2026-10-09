// Bugs: the bug runner's list as it works it (progress.py lane_list: its inbox/bugs items already in place, so no line
// of their own: the maintainer, on one shown twice, "duplicate?")
import type { BoardData } from '../model.ts'
import { LISTS } from '../lists.ts'
import { QueueList, type ListProps, type PickProps } from './QueueList.tsx'

export function Bugs({ data, ...list }: ListProps & PickProps & { data: BoardData }) {
  return <QueueList list="bugs" title="Bugs" items={LISTS.bugs.items(data)} empty="No bugs queued." {...list} />
}
