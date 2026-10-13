// "Pause here" on the queues (the maintainer, 2026-10-13: "when I hover over a number in the queue, a pause button
// appears and shows a preview of the line that splits the queue, and when I press it it places", "visible only on
// hover", "the same style as paused when you pause the in flight", "I'd also use the numbers column"): the queue's own
// hit layer (queuehit.tsx) draws nothing until the pointer is on an item's number; there it draws the amber ‖ and the
// line it would make over that row; a click places it (run-queue.sh pause-at), the line stands before that item as a
// Pause's, and a click on its ‖ or its × takes it away.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Node } from '../hooks/layout.ts'
import { RUNNING } from './fixtures.ts'
import { board, findAll, has, must, opened, said, stubs, TOOLS } from './kit.tsx'

const SECOND = RUNNING.queue!.next![1]!.title
const IN = { in: 'hit-queue' }

test("the queue's rows lie under its own hit layer, told what each row shown is: an item and its number, or a line", () => {
  const layer = findAll(board(RUNNING, 140), 'Client').find((n) => n.props?.key === 'hit-queue')
  expect(layer?.props).toMatchObject({ module: 'hooks/queuehit.tsx', props: { runner: 'the runner' } })
  const rows = (layer?.props?.props as { rows: { item?: { n: number; title: string } }[] }).rows
  expect(rows.slice(0, 2)).toEqual([{ item: { n: 1, title: RUNNING.queue!.next![0]!.title } }, { item: { n: 2, title: SECOND } }])
})

test('nothing shows until the pointer is on a number; there the amber ‖ and the line it would make over that row', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  const drawn = async () => said((await ui.drawn(IN)) as unknown as Node)
  expect(await drawn()).toBe('')
  await ui.pointer({ type: 'move', x: 1, y: 1, ...IN })
  expect(await drawn()).toMatch(/^ ‖  ── pause here: the runner stops before 2 · PR cards newest first, in every band, not by repo ─+$/)
  const chip = findAll((await ui.drawn(IN)) as unknown as Node, 'Text')[0]
  expect(chip?.props).toMatchObject({ backgroundColor: 'warning', color: 'inverseText', bold: true })   // as a Pause's ‖
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })                                               // off the number: gone
  expect(await drawn()).toBe('')
  await ui.pointer({ type: 'move', x: 2, y: 0, ...IN })
  await ui.pointer({ type: 'leave', x: 2, y: 0, ...IN })
  expect(await drawn()).toBe('')
})

test('a click on the number places it: run-queue.sh pause-at, the line right before that item at once; its ‖ takes it away', async ($, on) => {
  // the read says state/PAUSE-AT-queue as run-queue.sh pause-at left it: the last one's title, or none
  const marks = (c: { runs: string[][] }) => c.runs.filter((argv) => argv[0] === '/bin/bash' && argv.includes('pause-at'))
  const { calls } = stubs(on, (c) => ({ ...RUNNING, pause_at: marks(c).at(-1)?.[4] ? { queue: marks(c).at(-1)![4]! } : {} }))
  const ui = await opened($, 140)
  await ui.pointer({ type: 'down', x: 1, y: 1, button: 'left', ...IN })
  expect(marks(calls)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause-at', 'queue', SECOND]])
  await has(ui, ' Paused here by you')
  await ui.pointer({ type: 'down', x: 1, y: 1, button: 'left', ...IN })                              // the line's own ‖
  expect(marks(calls).at(-1)).toEqual(['/bin/bash', TOOLS + '/run-queue.sh', 'pause-at', 'queue'])
  expect(await ui.find({ type: 'Text', text: / Paused here by you/ })).toBeUndefined()
  await ui.pointer({ type: 'down', x: 30, y: 2, button: 'left', ...IN })                             // elsewhere: selects the list
  expect(marks(calls).length).toBe(2)
})

test("a read that holds a pause here draws its line right before that item, as a Pause's, in that queue only", () => {
  const b = board({ ...RUNNING, pause_at: { queue: SECOND } }, 140)
  const rows = findAll(must(b, 'queue'), 'Text').map((n) => said(n)).filter((t) => /Paused here by you|PR cards newest first|A push the channel/.test(t))
  expect(rows.findIndex((t) => /Paused here by you/.test(t))).toBe(rows.findIndex((t) => /PR cards newest first/.test(t)) - 1)
  const layer = findAll(b, 'Client').find((n) => n.props?.key === 'hit-queue')
  expect((layer?.props?.props as { rows: unknown[] }).rows[1]).toEqual({ pause: true })
  expect(findAll(b, 'Client').find((n) => n.props?.key === 'hit-bugs')?.props?.props).not.toMatchObject({ rows: [{ pause: true }] })
})
