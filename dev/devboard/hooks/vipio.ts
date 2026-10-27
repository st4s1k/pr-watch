// VIP on the board (the maintainer, 2026-10-27): a press on a hovered queue row's [ VIP ] (or [ un-VIP ] on a VIP row) runs
// run-queue.sh vip (unvip) <list> <title> (runner/ts/vip.ts); the row moves at once (afterVip), the next read shows how
// things stand (changedByPress drops a read begun before the press). A failure says so in a toast.
import type { EngineInterface } from 'claude-code'
import type { QueueKey } from './lists.ts'
import type { BoardData, QueueItem } from './model.ts'
import { runQueue } from './parkio.ts'
import { plain } from './reader/text.ts'
import { withVips } from './reader/vip.ts'
import { board, changedByPress } from './state.ts'

// The queue with <title> marked VIP (last of the marked), or its mark taken off
const marked = (next: QueueItem[], title: string, on: boolean): QueueItem[] => {
  const titles = next.filter((i) => i.vip && plain(i.title) !== plain(title)).map((i) => i.title)
  return withVips(next.map(({ vip: _, ...i }) => i), on ? [...titles, title] : titles)
}

// The board as it stands once <title> is marked VIP in queue <list>, or unmarked
export function afterVip(d: BoardData, list: QueueKey, title: string, on: boolean): BoardData {
  const q = <Q extends { next: QueueItem[] }>(x: Q): Q => ({ ...x, next: marked(x.next, title, on) })
  if (list === 'queue' && d.queue) return { ...d, queue: q(d.queue) }
  if (list === 'bugs' && d.bugs?.queue) return { ...d, bugs: { ...d.bugs, queue: q(d.bugs.queue) } }
  if (list === 'testfix' && d.testfix?.queue) return { ...d, testfix: { ...d.testfix, queue: q(d.testfix.queue) } }
  if (list === 'tools' && d.tools?.queue) return { ...d, tools: { ...d.tools, queue: q(d.tools.queue) } }
  return d
}

// [ VIP ] or [ un-VIP ]: the row moves at once, then run-queue.sh marks it
export async function markHere($: EngineInterface, list: QueueKey, title: string, on: boolean) {
  if (board.data) board.data = afterVip(board.data, list, title, on)
  changedByPress()
  $.ui.invalidate('ui.render')
  await runQueue($, on ? 'mark it VIP' : 'un-VIP it', [on ? 'vip' : 'unvip', list, title])
}
