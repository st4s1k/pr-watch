// An item built in parts, as the board draws it: the In flight card names the part and what it does, cut at the card's
// width; the Queue's line ends with its parts, grey, before its size and kind; an item with no parts as before.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { QueueItem } from '../hooks/model.ts'
import { IN_PARTS, RUNNING } from './fixtures.ts'
import { toasts } from '../hooks/toasts.ts'
import { board, findAll, must, said } from './kit.tsx'

test("In flight names the part being built of how many and what it does, cut at the card's width", () => {
  for (const cols of [60, 140]) {
    expect(said(must(board(IN_PARTS, cols), 'f-title')).trim()).toMatch(/^One look across the app, part 2 of 5: the main.*…$/)
  }
  expect(said(must(board(IN_PARTS, 1000), 'f-title')).trim())
    .toBe("One look across the app, part 2 of 5: the main page's rows, Reviewing now, the header row and the side column")
})

// IN_PARTS with its first item waiting, not building, and <parts>
const waiting = (parts?: QueueItem['parts']) =>
  ({ ...IN_PARTS, queue: { ...IN_PARTS.queue!, next: IN_PARTS.queue!.next.map((i, k) => (k ? i : { ...i, building: false, parts })) } })

test('the Queue: an item built in parts ends "5 parts · 1 shipped", grey, then its size and kind; no parts, no note', () => {
  for (const cols of [60, 140]) {
    expect(said(must(board(IN_PARTS, cols), 'queue0'))).toMatch(/ 5 parts · 1 shipped  building +$/)    // being built
    const line = must(board(waiting({ total: 5, shipped: 1 }), cols), 'queue0')
    expect(said(line)).toMatch(/^ 1  One look acr.*… +5 parts · 1 shipped  L · polish +$/)   // two columns less: the ‖
    expect(findAll(line, 'Text').find((t) => /parts/.test(said(t)))?.props?.dimColor).toBe(true)
  }
  expect(said(must(board(IN_PARTS, 140), 'queue1'))).not.toMatch(/parts/)
  expect(said(must(board(waiting({ total: 5, shipped: 0 }), 140), 'queue0'))).toMatch(/… +5 parts  L · polish +$/)   // none shipped yet
  expect(said(must(board(waiting(), 140), 'queue0'))).not.toMatch(/parts/)
  expect(said(must(board(RUNNING, 140), 'queue0'))).not.toMatch(/parts/)
})

test('a costly part toasts once, though its words change from its build to its check; the next part toasts again', () => {
  const costly = (item: string) => toasts({ ...IN_PARTS, flight: { ...IN_PARTS.flight!, item, units: 9, usual: 3 } })
    .filter((n) => n.key.startsWith('costly:')).map((n) => n.key)
  expect(costly(IN_PARTS.flight!.item)).toEqual(['costly:One look across the app, part 2'])
  expect(costly('One look across the app, part 2 of 5: PRs as rows, a bigger Reviewing now')).toEqual(['costly:One look across the app, part 2'])
  expect(costly('One look across the app, part 3 of 5: My PRs')).toEqual(['costly:One look across the app, part 3'])
  expect(costly('One look across the app, part 3 of 5')).toEqual(['costly:One look across the app, part 3'])   // no words of its own
  expect(costly('A plain item.')).toEqual(['costly:A plain item.'])
})
