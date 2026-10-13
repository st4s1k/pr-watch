// "Pause here" on the queues (the maintainer, 2026-10-13: "a pause button appearing when hovering over a row in the
// queue, any queue ... 'pause here' and a line will be drawn", then "I want the line to be visible as a preview, cause
// I need a visual feedback to be sure where the split off will be"): a dim ‖ at each row's end, lit under the pointer;
// under it, the pause line shows over that row before any click; a click runs run-queue.sh pause-at and draws the
// yellow line above that item at once; its × takes it away.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Node } from '../hooks/layout.ts'
import { RUNNING } from './fixtures.ts'
import { board, findAll, has, opened, said, stubs, TOOLS } from './kit.tsx'

const SECOND = RUNNING.queue!.next![1]!.title
const bars = (b: Node) => findAll(b, 'Button').filter((n) => String(n.props?.key).startsWith('pause-at-queue-'))

// The hover itself (the ‖ and its line lit together, one scope) is the surface's: the test kit's elements keep no
// hover, so a real terminal checks it ("See the real terminal" in the create-mod skill)
test("each queue row has a dim ‖; drawn hidden over its row, the pause line it would make", () => {
  const b = board(RUNNING, 140)
  expect(bars(b)[1]?.props).toMatchObject({ key: 'pause-at-queue-1', label: '‖', plain: true, dimColor: true })
  const preview = findAll(b, 'Box').find((n) => n.props?.key === 'pa-queue-1-p')
  expect(preview?.props).toMatchObject({ position: 'absolute', top: 0, display: 'none' })
  expect(said(preview)).toMatch(/^‖ ── pause here: the runner stops before 2 · PR cards newest first/)
})

test('a click on ‖ runs run-queue.sh pause-at and the line shows at once above that item; × takes it away', async ($, on) => {
  // the read says state/PAUSE-AT-queue as run-queue.sh pause-at left it: the last one's title, or none
  const marks = (c: { runs: string[][] }) => c.runs.filter((argv) => argv[0] === '/bin/bash' && argv.includes('pause-at'))
  const { calls } = stubs(on, (c) => ({ ...RUNNING, pause_at: marks(c).at(-1)?.[4] ? { queue: marks(c).at(-1)![4]! } : {} }))
  const ui = await opened($, 140)
  const runs = () => marks(calls)
  await ui.press({ key: String(bars((await ui.drawn()) as unknown as Node)[1]!.props?.key) })
  expect(runs()).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause-at', 'queue', SECOND]])
  await has(ui, /^‖ ── paused here by you: the runner stops before this item/)
  await ui.press({ key: 'pause-at-x-queue' })
  expect(runs().at(-1)).toEqual(['/bin/bash', TOOLS + '/run-queue.sh', 'pause-at', 'queue'])
  expect(await ui.find({ type: 'Text', text: /paused here by you/ })).toBeUndefined()
})

test("a read that holds a pause here draws its line right before that item, in that queue only", () => {
  const b = board({ ...RUNNING, pause_at: { queue: SECOND } }, 140)
  const rows = findAll(b, 'Text').map((n) => said(n)).filter((t) => /paused here by you|PR cards newest first|A push the channel/.test(t))
  expect(rows.findIndex((t) => /paused here by you/.test(t))).toBe(rows.findIndex((t) => /PR cards newest first/.test(t)) - 1)
  expect(findAll(b, 'Button').some((n) => n.props?.key === 'pause-at-x-queue')).toBe(true)
  expect(findAll(b, 'Button').some((n) => n.props?.key === 'pause-at-x-bugs')).toBe(false)
})
