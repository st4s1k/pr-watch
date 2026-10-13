// "Pause here" on the queues (the maintainer, 2026-10-13: "when I hover over a number in the queue, a pause button
// appears and shows a preview of the line that splits the queue, and when I press it it places", "visible only on
// hover", "the same style as paused when you pause the in flight", "I'd also use the numbers column"): the queue's own
// hit layer (queuehit.tsx) draws nothing; with the pointer on an item's number the queue gets the line it would make as
// a row of its own right before that item (2026-10-14: "insert the preview as a new row in the queue, visually, so
// that it doesn't overlap with a real queue item"), none on the item a pause stands before already ("maybe don't show
// the preview for the line that already has been placed"); a click places it (run-queue.sh pause-at), the line stands
// before that item as a Pause's, its words amber, a faded amber after its name ("faded but yellow"; "not dim yellow":
// dim drew them grey); no ×: under the pointer its ‖ turns into ✕ and its words into "Remove pause" ("just change the
// shape of the pause icon inside the button to X and text Remove pause"), and a click there takes it away.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Node } from '../hooks/layout.ts'
import { hex, PALETTES } from '../hooks/palette.ts'
import { RUNNING } from './fixtures.ts'
import { board, drawn, findAll, has, must, opened, said, stubs, TOOLS, type Ui } from './kit.tsx'

const SECOND = RUNNING.queue!.next![1]!.title
const IN = { in: 'hit-queue' }

test("the queue's rows lie under its own hit layer, told what each row shown is: an item and its number, or a line", () => {
  const layer = findAll(board(RUNNING, 140), 'Client').find((n) => n.props?.key === 'hit-queue')
  expect(layer?.props).toMatchObject({ module: 'hooks/queuehit.tsx' })
  const rows = (layer?.props?.props as { rows: { item?: { n: number; title: string } }[] }).rows
  expect(rows.slice(0, 2)).toEqual([{ item: { n: 1, title: RUNNING.queue!.next![0]!.title } }, { item: { n: 2, title: SECOND } }])
})

const FIRST = RUNNING.queue!.next![0]!.title
// Where in the queue card's text: <what>'s first 20 characters
const place = async (ui: Ui, what: string) => (await drawn(ui, 'queue')).indexOf(what.slice(0, 20))

test('on a number, the line it would make is a row of its own right before that item; nothing over the rows', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).not.toMatch(/Pause here/)
  await ui.pointer({ type: 'move', x: 1, y: 1, ...IN })
  await has(ui, ' Pause here')
  await has(ui, ' · the runner stops before 2')
  expect(await place(ui, ' Pause here')).toBeGreaterThan(await place(ui, FIRST))
  expect(await place(ui, ' Pause here')).toBeLessThan(await place(ui, SECOND))   // 2 is a row down, drawn whole
  expect(said((await ui.drawn(IN)) as unknown as Node)).toBe('')                 // the hit layer draws nothing
  await ui.pointer({ type: 'move', x: 30, y: 1, ...IN })                         // on the new row: it stays
  expect(await drawn(ui, 'queue')).toMatch(/Pause here/)
  await ui.pointer({ type: 'move', x: 30, y: 2, ...IN })                         // on 2's title: gone
  expect(await drawn(ui, 'queue')).not.toMatch(/Pause here/)
  await ui.pointer({ type: 'move', x: 1, y: 0, ...IN })
  await ui.pointer({ type: 'leave', x: 1, y: 0, ...IN })
  expect(await drawn(ui, 'queue')).not.toMatch(/Pause here/)
})

test('a click on the new row places it, anywhere on it', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 1, y: 1, ...IN })
  await ui.pointer({ type: 'down', x: 30, y: 1, button: 'left', ...IN })
  expect(calls.runs.filter((argv) => argv.includes('pause-at'))).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause-at', 'queue', SECOND]])
})

test('on the number of the item its pause stands before: no new row; a click there leaves the pause', async ($, on) => {
  const { calls } = stubs(on, [{ ...RUNNING, pause_at: { queue: SECOND } }])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 1, y: 2, ...IN })                          // 2, under its pause line
  expect(await drawn(ui, 'queue')).not.toMatch(/Pause here/)
  await ui.pointer({ type: 'down', x: 1, y: 2, button: 'left', ...IN })
  expect(calls.runs.filter((argv) => argv.includes('pause-at'))).toEqual([])
  await has(ui, ' Paused here by you')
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

test('on the placed line\'s ‖: ✕ Remove pause in its place, no × at its end; off it, the line as it was', async ($, on) => {
  stubs(on, [{ ...RUNNING, pause_at: { queue: SECOND } }])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).not.toMatch(/×/)
  await ui.pointer({ type: 'move', x: 1, y: 1, ...IN })                          // the pause line, before 2
  await has(ui, ' ✕ ')
  await has(ui, ' Remove pause')
  expect(await drawn(ui, 'queue')).not.toMatch(/Paused here by you|Pause here/)
  await ui.pointer({ type: 'move', x: 30, y: 1, ...IN })
  await has(ui, ' Paused here by you')
  expect(await drawn(ui, 'queue')).not.toMatch(/Remove pause/)
})

test("a read that holds a pause here draws its line right before that item, as a Pause's, in that queue only", () => {
  const b = board({ ...RUNNING, pause_at: { queue: SECOND } }, 140)
  const rows = findAll(must(b, 'queue'), 'Text').map((n) => said(n)).filter((t) => /Paused here by you|PR cards newest first|A push the channel/.test(t))
  expect(rows.findIndex((t) => /Paused here by you/.test(t))).toBe(rows.findIndex((t) => /PR cards newest first/.test(t)) - 1)
  const layer = findAll(b, 'Client').find((n) => n.props?.key === 'hit-queue')
  expect((layer?.props?.props as { rows: unknown[] }).rows[1]).toEqual({ pause: true })
  expect(findAll(b, 'Client').find((n) => n.props?.key === 'hit-bugs')?.props?.props).not.toMatchObject({ rows: [{ pause: true }] })
  const after = findAll(must(b, 'queue'), 'Text').find((n) => said(n) === ' · the runner stops before 2')   // its number: "this item" said not which
  expect([after?.props?.color, after?.props?.dimColor]).toEqual([hex(PALETTES.dark.warningLo), undefined])   // faded amber, not grey
})
