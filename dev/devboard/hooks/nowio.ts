// Build now on the board (the maintainer, 2026-10-27): a press on a hovered queue row's [ Build now ] asks once on the row
// (view.asks); Yes runs run-queue.sh build-now <list> <title> (runner/ts/buildnow.ts), the row at the top of its list at
// once (afterNow), the next read shows how things stand (changedByPress drops a read begun before the press); No puts the
// row back. A failure says so in a toast.
import type { EngineInterface } from 'claude-code'
import type { QueueKey } from './lists.ts'
import type { BoardData } from './model.ts'
import { runQueue } from './parkio.ts'
import { withNext } from './reader/buildnow.ts'
import { board, changedByPress, view } from './state.ts'

// The board as it stands once <title> is asked for in queue <list>: first of the waiting, next by you
export function afterNow(d: BoardData, list: QueueKey, title: string): BoardData {
  if (list === 'queue' && d.queue) return { ...d, queue: { ...d.queue, next: withNext(d.queue.next, title) } }
  if (list === 'bugs' && d.bugs?.queue) return { ...d, bugs: { ...d.bugs, queue: { ...d.bugs.queue, next: withNext(d.bugs.queue.next, title) } } }
  if (list === 'testfix' && d.testfix?.queue) return { ...d, testfix: { ...d.testfix, queue: { ...d.testfix.queue, next: withNext(d.testfix.queue.next, title) } } }
  if (list === 'tools' && d.tools?.queue) return { ...d, tools: { ...d.tools, queue: { ...d.tools.queue, next: withNext(d.tools.queue.next, title) } } }
  return d
}

// The question on queue <list>'s row titled <title>, or none ('': No)
export function askNow($: EngineInterface, list: QueueKey, title: string) {
  if ((view.asks[list] ?? '') === title) return
  view.asks = { ...view.asks, [list]: title || undefined }
  $.ui.invalidate('ui.render')
}

// [ Yes ]: it builds next
export async function buildNowHere($: EngineInterface, list: QueueKey, title: string) {
  if (board.data) board.data = afterNow(board.data, list, title)
  view.asks = { ...view.asks, [list]: undefined }
  changedByPress()
  $.ui.invalidate('ui.render')
  await runQueue($, 'build it now', ['build-now', list, title])
}
