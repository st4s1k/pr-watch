// Every lane's Parked, last in the lane (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover
// from queue somehow)"): each item its day and time, title and why, newest first; [ Unpark ] on the hovered row that has
// its text kept; "N parked" on every heading, 0 too; an empty Parked not drawn; the Parked row of Waiting on the side gone.
// A Park moves the row from the queue to Parked at once, an Unpark takes it out of Parked.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { afterPark, afterUnpark } from '../hooks/parkio.ts'
import { PARKED, PARKED_ROWS, RUNNING, SHIPPING } from './fixtures.ts'
import { blocks, board, clickTitle, drawn, has, keyOf, must, opened, said, stubs, TOOLS } from './kit.tsx'

const WITH = { ...SHIPPING, parked: PARKED }
const IN = { in: 'hit-queueParked' }

test('each lane holds its Parked after its Done; an empty one is not drawn', () => {
  for (const cols of [140, 95, 60]) {
    const b = board(WITH, cols)
    expect(blocks(must(b, 'group-features-in')).map(keyOf).at(-1)).toBe('queueParked')
    expect(blocks(must(b, 'group-bugs-in')).map(keyOf).at(-1)).toBe('bugsParked')
    expect(blocks(must(b, 'group-tests-in')).map(keyOf).at(-1)).toBe('testfixParked')
  }
  expect(blocks(must(board(WITH, 95, { tools: true }), 'group-tools-in')).map(keyOf)).toContain('toolsParked')
  const empty = board({ ...WITH, parked: { queue: [] } }, 95)
  expect(blocks(must(empty, 'group-features-in')).map(keyOf)).not.toContain('queueParked')
})

test('its rows: day and time, title, why at the right; no button until the pointer is on the row', () => {
  const card = must(board(WITH, 140), 'queueParked')
  expect(said(must(card, 'qp0'))).toMatch(/^10-24 09:12  Review cards fold their finished steps +check failed twice +$/)
  expect(said(must(card, 'qp0'))).not.toContain('Unpark')
  expect(said(must(card, 'qp3'))).toMatch(/^ +A question left by hand +Which way\?/)    // by hand: no day
})

test('every heading says how many are parked, 0 too, amber when any', () => {
  expect(said(must(board(WITH, 140), 'group-features-h'))).toMatch(/ · 0 done · 6 parked ─*$/)
  expect(said(must(board(SHIPPING, 140), 'group-bugs-h'))).toMatch(/ · 0 done · 0 parked ─*$/)
  expect(said(must(board(WITH, 140), 'group-tools-h'))).toMatch(/ · 6 parked ─*$/)
})

test('Waiting on the side has no Parked row', () => {
  const waiting = must(board({ ...WITH, queue: { ...RUNNING.queue!, parked: ['Something waits'] } }, 140), 'waiting')
  expect(said(waiting)).not.toContain('Parked')
  expect(said(waiting)).not.toContain('Something waits')
})

test('the pointer on a row shows [ Unpark ] on it, if its text is kept; a click there puts it back: run-queue.sh unpark, the row gone at once', async ($, on) => {
  const { calls } = stubs(on, [WITH])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 3, ...IN })                          // the row by hand: no file, no button
  expect(await drawn(ui, 'queueParked')).not.toContain('[ Unpark ]')
  await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
  expect(await drawn(ui, 'queueParked')).toContain('[ Unpark ]')
  await ui.pointer({ type: 'down', x: 20, y: 0, button: 'left', ...IN })          // not on the button: nothing runs
  expect(calls.runs.filter((argv) => argv.includes('unpark'))).toEqual([])
  await ui.pointer({ type: 'down', x: 138, y: 0, button: 'left', ...IN })
  expect(calls.runs.filter((argv) => argv.includes('unpark'))).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'unpark', 'app',
    PARKED_ROWS[0]!.title, PARKED_ROWS[0]!.file!]])
  expect(await drawn(ui, 'queueParked')).not.toContain(PARKED_ROWS[0]!.title)
  await has(ui, PARKED_ROWS[1]!.title)
})

test("a tools row goes back through the tools' queue folder: run-queue.sh unpark tools <title>", async ($, on) => {
  const { calls } = stubs(on, [WITH])
  const ui = await opened($, 140)
  await clickTitle(ui, 'group-tools-title')                                        // the Tools lane is folded at first
  await ui.pointer({ type: 'move', x: 20, y: 0, in: 'hit-toolsParked' })
  await ui.pointer({ type: 'down', x: 138, y: 0, button: 'left', in: 'hit-toolsParked' })
  expect(calls.runs.filter((argv) => argv.includes('unpark'))).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'unpark', 'tools',
    PARKED_ROWS[0]!.title]])
})

test('afterPark moves the row from its queue to the top of Parked, "parked by you"; afterUnpark takes it out', () => {
  const title = RUNNING.queue!.next![1]!.title
  const parked = afterPark(WITH, 'queue', title, new Date(2026, 9, 25, 9, 5))
  expect(parked.queue!.next.map((i) => i.title)).not.toContain(title)
  expect(parked.queue!.count).toBe(RUNNING.queue!.next!.length - 1)
  expect(parked.parked!.queue![0]).toEqual({ title, day: '10-25 09:05', why: 'parked by you' })
  expect(parked.parked!.queue!.length).toBe(PARKED_ROWS.length + 1)
  expect(parked.parked!.bugs).toEqual(PARKED_ROWS)                                // the other lanes as they were
  const back = afterUnpark(parked, 'queueParked', title)
  expect(back.parked!.queue).toEqual(PARKED_ROWS)
})

test('an opened card keeps its status on the title line, and its body does not say it again', () => {
  // the maintainer, 2026-10-25: "these should always be in the title … they consume an extra line expanded"
  const card = must(board(WITH, 140), 'queueParked')
  expect(said(must(card, 'queueParked-h')).trim()).toBe('▾ PARKED  6')
  expect(said(must(card, 'queueParked-about'))).toBe('1–4 of 6')                          // the body says only where it stands
})
