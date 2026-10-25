// Every cut line on the board shows its whole text on hover (the maintainer, 2026-10-20: "hovering here doesn't show full
// text"): In flight's title, Released's lines, Errors' lines and their "→" lines, the Queue's building row. With the pointer on
// a line in its card's hit layer, it is drawn whole, wrapped under itself; away, it is cut with … again. Notifications:
// toasts.test.ts. A queue's item rows: queuehover.test.ts.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, ErrorRow } from '../hooks/model.ts'
import { ERROR_ROWS, RUNNING, SHIPPING, SHIPPING_FLIGHT } from './fixtures.ts'
import { clickTitle, drawn, opened, stubs, type Ui } from './kit.tsx'

const LONG = 'A story\'s session shows its PRs\' state in a status line at the bottom of its window, written by code, ' +
  'one line per PR of the story, from the same state the cards show'
const END = 'the cards show'               // the end of the text, on its last line
const BUG = 'A queued bug whose title is long enough to be cut in the card, one line only, until the pointer is on it'
const BUG_END = 'until the pointer is on it'

// The row of a card's hit layer that holds the line keyed `line`
async function rowOf(ui: Ui, card: string, line: string) {
  const layer = await ui.find({ key: 'hit-' + card })
  const rows = (layer?.props?.props as { rows: { title: string }[] }).rows
  return rows.findIndex((r) => r.title === line)
}

// The card's line `line`: cut; the pointer on it draws it whole (also on its second row); away, cut again
async function opensWhole(ui: Ui, card: string, line: string, end: string) {
  const IN = { in: 'hit-' + card }
  const y = await rowOf(ui, card, line)
  expect(y).toBeGreaterThan(0)
  expect(await drawn(ui, card)).not.toContain(end)
  await ui.pointer({ type: 'move', x: 20, y, ...IN })
  expect(await drawn(ui, card)).toContain(end)
  await ui.pointer({ type: 'move', x: 20, y: y + 1, ...IN })                  // on its second row: it stays open
  expect(await drawn(ui, card)).toContain(end)
  await ui.pointer({ type: 'leave', x: 20, y: y + 1, ...IN })
  expect(await drawn(ui, card)).not.toContain(end)
}

const errors: ErrorRow[] = [{ ...ERROR_ROWS[1]!, message: LONG, outcome: { ...ERROR_ROWS[1]!.outcome!, kind: 'bug', text: BUG, title: BUG } }]

test('errors: a long message and its "→ bug queued" line open whole on hover, each on its own', async ($, on) => {
  stubs(on, [{ ...SHIPPING, errors }])
  const ui = await opened($, 100)
  await clickTitle(ui, 'errors')
  await opensWhole(ui, 'errors', 'e-0', END)
  await opensWhole(ui, 'errors', 'e-o-0', BUG_END)
})

test('in flight: a long title opens whole on hover, in a lane', async ($, on) => {
  stubs(on, [{ ...SHIPPING, flight: { ...SHIPPING_FLIGHT, item: LONG } }])
  const ui = await opened($, 100)
  await opensWhole(ui, 'flight', 'f-title', END)
})

test('released: a long titles line opens whole on hover', async ($, on) => {
  stubs(on, [{ ...SHIPPING, releases: [{ tag: 'v1.72.3', when: '00:36', titles: [LONG], cost: 1 }] }])
  const ui = await opened($, 100)
  const IN = { in: 'hit-released' }
  expect(await drawn(ui, 'released')).not.toContain(END)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'released')).toContain(END)
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'released')).not.toContain(END)
})

// The item being built: its title opens whole too, but it has no pause here and no [ Park ]
const building = (title: string): BoardData => ({ ...RUNNING, queue: { ...RUNNING.queue!,
  next: RUNNING.queue!.next!.map((i, k) => (k === 0 ? { ...i, title, building: true } : i)) } })

test('queue: the building row opens whole on hover and cuts again away; no pause and no park on it', async ($, on) => {
  const { calls } = stubs(on, [building(LONG)])
  const ui = await opened($, 100)
  const IN = { in: 'hit-queue' }
  expect(await drawn(ui, 'queue')).not.toContain(END)
  await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
  expect(await drawn(ui, 'queue')).toContain(END)
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', ...IN })        // its number: no pause here
  await ui.pointer({ type: 'down', x: 98, y: 0, button: 'left', ...IN })       // its end: no [ Park ]
  expect(calls.runs.filter((argv) => argv.includes('pause-at') || argv.includes('park'))).toEqual([])
  await ui.pointer({ type: 'leave', x: 20, y: 0, ...IN })
  expect(await drawn(ui, 'queue')).not.toContain(END)
})

test('a leave from one card after the enter on the next keeps the next one open', async ($, on) => {
  stubs(on, [{ ...SHIPPING, errors, flight: { ...SHIPPING_FLIGHT, item: LONG } }])
  const ui = await opened($, 100)
  await clickTitle(ui, 'errors')
  const flight = await rowOf(ui, 'flight', 'f-title')
  const err = await rowOf(ui, 'errors', 'e-0')
  await ui.pointer({ type: 'move', x: 20, y: flight, in: 'hit-flight' })
  await ui.pointer({ type: 'move', x: 20, y: err, in: 'hit-errors' })          // the next card's enter first
  await ui.pointer({ type: 'leave', x: 20, y: flight, in: 'hit-flight' })      // then the last one's leave
  expect(await drawn(ui, 'errors')).toContain(END)
  expect(await drawn(ui, 'flight')).not.toContain(END)
})
