// A queue item's whole title on hover (the maintainer, 2026-10-19: "I want to see the full text on hover for an item in
// the queue, I see only ... at the end of the line"): with the pointer on an item's title in its queue's hit layer
// (queuehit.tsx), that row unfolds in place to its whole title, wrapped under it; the rows below move down; the
// pointer away, it folds back to one line with "…". Only the title, not the item's text.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { RUNNING } from './fixtures.ts'
import { drawn, opened, stubs, TOOLS } from './kit.tsx'

const LONG = 'A story\'s session shows its PRs\' state in a status line at the bottom of its window, written by code, ' +
  'one line per PR of the story, from the same state the cards show'
const DATA = { ...RUNNING, queue: { ...RUNNING.queue!, next: RUNNING.queue!.next!.map((i, k) => (k === 1 ? { ...i, title: LONG } : i)) } }
const IN = { in: 'hit-queue' }
const END = 'the cards show'               // the end of the title, on its last line

test('a long title is cut with … until the pointer is on it', async ($, on) => {
  stubs(on, [DATA])
  const ui = await opened($, 100)
  expect(await drawn(ui, 'queue')).toMatch(/…/)
  expect(await drawn(ui, 'queue')).not.toContain(END)
})

test('on its title, the row unfolds to the whole title; the rows below move down; away, it folds back', async ($, on) => {
  stubs(on, [DATA])
  const ui = await opened($, 100)
  const third = RUNNING.queue!.next![2]!.title
  const before = (await drawn(ui, 'queue')).indexOf(third)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  const open = await drawn(ui, 'queue')
  expect(open).toContain(END)
  expect(open.indexOf(third)).toBeGreaterThan(before)                         // a row or more down
  await ui.pointer({ type: 'move', x: 20, y: 2, ...IN })                      // on its second line: it stays open
  expect(await drawn(ui, 'queue')).toContain(END)
  await ui.pointer({ type: 'leave', x: 20, y: 2, ...IN })
  expect(await drawn(ui, 'queue')).not.toContain(END)
})

test('the hit layer is told each line the open item takes, so the rows under it still mean theirs', async ($, on) => {
  stubs(on, [DATA])
  const ui = await opened($, 100)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  const layer = await ui.find({ key: 'hit-queue' })
  const rows = (layer?.props?.props as { rows: { item?: { title: string } }[] }).rows
  const taken = rows.filter((r) => r.item?.title === LONG).length
  expect(taken).toBeGreaterThan(1)
  expect(rows[1 + taken]?.item?.title).toBe(RUNNING.queue!.next![2]!.title)
})

// Park from the queue (the maintainer, 2026-10-24: "park on hover from queue somehow"): the row under the pointer ends with
// [ Park ]; a click on its last columns parks it (run-queue.sh park - "parked by you" <title>) and it leaves the queue at
// once; the item being built has none
test('the hovered row ends with [ Park ]; a click on its last columns parks it, nothing but there does', async ($, on) => {
  const { calls } = stubs(on, [DATA])
  const ui = await opened($, 140)
  const second = DATA.queue.next[1]!.title
  expect(await drawn(ui, 'queue')).not.toContain('[ Park ]')
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'queue')).toContain('[ Park ]')
  await ui.pointer({ type: 'down', x: 20, y: 1, button: 'left', ...IN })
  expect(calls.runs.filter((argv) => argv.includes('park'))).toEqual([])
  await ui.pointer({ type: 'down', x: 125, y: 1, button: 'left', ...IN })               // [ Park ] stands before [ Build now ] (buildnow.test.ts)
  expect(calls.runs.filter((argv) => argv.includes('parkinbox'))).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'queuedir', 'parkinbox', second, 'parked by you']])
  expect(await drawn(ui, 'queue')).not.toContain(second.slice(0, 20))
})

test('the item being built has no [ Park ]: a click on its row parks nothing', async ($, on) => {
  const building = { ...DATA, queue: { ...DATA.queue, next: DATA.queue.next.map((i, k) => (k === 0 ? { ...i, building: true } : i)) } }
  const { calls } = stubs(on, [building])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
  await ui.pointer({ type: 'down', x: 138, y: 0, button: 'left', ...IN })
  expect(await drawn(ui, 'queue')).not.toContain('[ Park ]')
  expect(calls.runs.filter((argv) => argv.includes('park'))).toEqual([])
})

// The hovered row sits on a faint band, its text bold, its tag in the text colour (the maintainer, 2026-10-22: "B"):
// painted from the hit layer's hover, so the row's key 'band-<list><k>' exists only under the pointer
test('the hovered row has the band, bold text and no colour; the others and a left list have none', async ($, on) => {
  stubs(on, [DATA])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'band-queue1' })).toBeUndefined()
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  const band = await ui.find({ key: 'band-queue1' })
  expect(band?.props.backgroundColor).toBe('userMessageBackground')
  expect(await ui.find({ key: 'band-queue0' })).toBeUndefined()
  expect(await ui.find({ key: 'band-queue2' })).toBeUndefined()
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  expect(await ui.find({ key: 'band-queue1' })).toBeUndefined()
})
