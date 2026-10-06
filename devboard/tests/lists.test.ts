// The lists that scroll (Next up, Bugs, Released) and the hit layers: a click selects a list, its keys and the wheel
// move it; a click anywhere else lets it go; with none selected the keys move the board.
import { expect, test } from 'claude-code/testing'
import { boardRow, place, STEP_MS, wheel } from '../hooks/layout.ts'
import { isList } from '../hooks/lists.ts'
import { shimmerCells } from '../hooks/paint.ts'
import { PALETTES } from '../hooks/palette.ts'
import { BUGS_BUILDING, LONG, MANY_RELEASES, queueBuilding, RUNNING, SHIPPING } from './fixtures.ts'
import { board, click, drawBoard, drawn, edge, find, findAll, has, must, opened, rgb, said, stubs, texts } from './kit.tsx'

test('Next up holds the whole queue four at a time; ▲ ▼ move it, and stop at the ends', async ($, on) => {
  expect(texts(must(board(LONG, 80, { tops: { next: 0 } }), 'next')).join('|')).toMatch(/1–4 of 10/)
  expect(texts(must(board(LONG, 80, { tops: { next: 4 } }), 'next')).join('|')).toMatch(/5–8 of 10.*Item 5/)
  expect(texts(must(board(LONG, 80, { tops: { next: 99 } }), 'next')).join('|')).toMatch(/7–10 of 10.*Item 7/)
  expect(texts(must(board(RUNNING, 80), 'next')).join('|')).toMatch(/52 in the queue/)
  stubs(on, [LONG])
  const ui = await opened($, 80)
  await ui.press({ key: 'q-down' })                                      // its ▲ ▼, drawn over its hit layer
  await has(ui, 'Item 5')
  await ui.press({ key: 'q-up' })
  await ui.press({ key: 'q-up' })
  await has(ui, 'Item 1')
})

test('a click in a list selects it, highlighted; then its keys scroll it a row or a page; one list at a time', async ($, on) => {
  stubs(on, [{ ...LONG, bugs: BUGS_BUILDING, releases: MANY_RELEASES }])
  const ui = await opened($, 140)
  expect(await edge(ui, 'next')).toBeUndefined()
  await click(ui, 'next')
  expect(await edge(ui, 'next')).toBe('#93a5ff')                                         // the board's blue
  expect((await ui.find({ key: 'next' }))?.props.backgroundColor).toBe(undefined)
  await ui.key({ key: 'down', in: 'hit-next' })
  expect(await drawn(ui, 'next')).toMatch(/2–5 of 10.*Item 2/)
  await ui.key({ key: 'pagedown', in: 'hit-next' })
  await ui.key({ key: 'pagedown', in: 'hit-next' })
  expect(await drawn(ui, 'next')).toMatch(/7–10 of 10.*Item 7/)                         // stops at the bottom
  await click(ui, 'released')
  expect(await edge(ui, 'released')).toBe('#93a5ff')
  expect(await edge(ui, 'next')).toBeUndefined()                                         // one at a time
  await ui.key({ key: 'down', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(/2–4 of 8.*v1\.72\.8/)
  await ui.press({ key: 'show' })                                                        // a button lets it go
  expect(await edge(ui, 'released')).toBeUndefined()
})

test('a click anywhere but the selected list lets it go: the background, a plain card, a line, another list', async ($, on) => {
  stubs(on, [{ ...LONG, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  for (const elsewhere of ['bg-root', 'bg-row-queues', 'flight', 'usage', 'tests', 'waiting', 'states', 'head', 'bg-board']) {
    await click(ui, 'next')
    expect(await edge(ui, 'next')).toBe('#93a5ff')
    await click(ui, elsewhere)
    expect([elsewhere, await edge(ui, 'next')]).toEqual([elsewhere, undefined])
  }
  await click(ui, 'next')
  await click(ui, 'next')                                                                // a second click keeps it
  expect(await edge(ui, 'next')).toBe('#93a5ff')
  await click(ui, 'bugs')                                                                // another list takes it
  expect([await edge(ui, 'next'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', in: 'gate-box' })         // the gate's box too
  expect(await edge(ui, 'bugs')).toBeUndefined()
  await click(ui, 'next')
  await ui.press({ key: 'b-down' })                                                      // a list's ▲ ▼ select that list
  expect([await edge(ui, 'next'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
})

test('every card and line has a hit layer over it; buttons and the gate box lie over the hit layers', async ($, on) => {
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  for (const key of ['flight', 'bug-flight', 'tests', 'usage', 'next', 'bugs', 'released', 'waiting', 'sessions', 'head', 'states']) {
    const kids = (await ui.find({ key: 'w-' + key }))?.children as { props: Record<string, unknown>; children: { props: Record<string, unknown> }[] }[]
    expect([key, kids[1]?.children[0]?.props.key]).toEqual([key, 'hit-' + key])
    expect(kids[1]?.props.position).toBe('absolute')
  }
  const head = (await ui.find({ key: 'w-head' }))?.children as { type: string; props: Record<string, unknown>; children: { type: string }[] }[]
  expect(head.at(-1)?.props).toMatchObject({ position: 'absolute', top: 0, left: 127 })   // Close: over its room in the line
  expect(head.at(-1)?.children[0]?.type).toBe('Button')
  const usage = (await ui.find({ key: 'w-usage' }))?.children as { children: { props: Record<string, unknown> }[] }[]
  expect(usage.at(-1)?.children[0]?.props.key).toBe('gate-box')
  const root = (await ui.find({ key: 'root' }))?.children as { children: { props: Record<string, unknown> }[] }[]
  expect(root[0]?.children[0]?.props.key).toBe('hit-bg-root')                            // under all
})

test('with no list selected, a hit layer\'s arrow and page keys move the board: to a row marker', async ($, on) => {
  expect([boardRow('down', 0, 10, 41), boardRow('up', 0, 10, 41), boardRow('pagedown', 5, 10, 41), boardRow('end', 0, 10, 41),
    boardRow('home', 3, 10, 41), boardRow('down', 31, 10, 41), boardRow('x', 0, 10, 41)]).toEqual([1, null, 14, 31, 0, null, null])
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'row-1' }))?.props).toMatchObject({ position: 'absolute', top: 1, left: 0 })
})

test('the wheel over a list moves it a row a step, slowly; at its ends it stays the list\'s; elsewhere the pane scrolls', () => {
  const laid = board({ ...LONG, bugs: { ...BUGS_BUILDING } }, 80, { tops: { next: 0, bugs: 0 } })
  const box = place(laid, 80, 'next')!
  const pad = { x: 2, y: 1 }
  const over = { row: box.top + 3 + pad.y, column: box.left + 5 + pad.x }
  const lists = { next: { n: 10, rows: 4 }, bugs: { n: 6, rows: 4 }, tools: { n: 2, rows: 4 }, released: { n: 2, rows: 3 } }
  const base = { board: laid, cols: 80, offset: 0, pad, lists, now: 1000, last: 0 }
  const at = (tops: object, by: number, now = 1000, last = 0, selected: 'next' | 'bugs' | null = 'next') =>
    wheel({ ...base, pointer: over, tops, by, now, last, selected })
  expect(at({ next: 0 }, 1, 1000, 0, null)).toBe(null)                           // nothing selected: the pane scrolls
  expect(at({ next: 0 }, 1, 1000, 0, 'bugs')).toBe(null)                         // another list selected: the pane too
  expect(wheel({ ...base, tops: { next: 0 }, by: 1, selected: 'next' })).toEqual({ key: 'next', to: 1 })    // an arrow
  expect(wheel({ ...base, tops: { next: 0 }, by: 20, selected: 'next' })).toEqual({ key: 'next', to: 4 })   // a page
  expect(wheel({ ...base, tops: { next: 6 }, by: 1, selected: 'next' })).toEqual({ key: 'next', to: 6 })    // its end
  expect(at({ next: 0 }, 1)).toEqual({ key: 'next', to: 1 })
  expect(at({ next: 0 }, 5)).toEqual({ key: 'next', to: 1 })                    // a crowd of ticks is still one row
  expect(at({ next: 3 }, -4)).toEqual({ key: 'next', to: 2 })
  expect(at({ next: 0 }, 1, 1000, 1000 - STEP_MS + 1)).toEqual({ key: 'next', to: 0 })   // too soon after the last move
  expect(at({ next: 0 }, -1)).toEqual({ key: 'next', to: 0 })                   // at the top: the list keeps the tick
  expect(at({ next: 6 }, 1)).toEqual({ key: 'next', to: 6 })                    // at the bottom too
  expect(wheel({ ...base, pointer: { ...over, row: over.row - 10 }, offset: 10, tops: { next: 0 }, by: 1, selected: 'next' })).toEqual({ key: 'next', to: 1 })
  const bugs = place(laid, 80, 'bugs')!
  const overBugs = { row: bugs.top + 2 + pad.y, column: bugs.left + 3 + pad.x }
  expect(wheel({ ...base, pointer: overBugs, tops: { bugs: 0 }, by: 1, selected: 'bugs' })).toEqual({ key: 'bugs', to: 1 })
  expect(wheel({ ...base, pointer: overBugs, lists: { ...lists, bugs: { n: 3, rows: 4 } }, tops: {}, by: 1, selected: 'bugs' })).toBe(null)   // shown whole
  expect(wheel({ ...base, pointer: overBugs, tops: {}, by: 1, selected: 'next' })).toBe(null)   // over Bugs while Next up is selected
  const flight = place(laid, 80, 'flight')!
  expect(wheel({ ...base, pointer: { row: flight.top + 1 + pad.y, column: flight.left + 3 + pad.x }, tops: {}, by: 1, selected: 'next' })).toBe(null)
})

test('Bugs beside Next up: its items, the one being built in the running blue with a light along it, no inbox line of its own', async ($, on) => {
  const { tree, moving } = drawBoard({ ...SHIPPING, bugs: BUGS_BUILDING }, 140)
  const list = must(tree, 'bugs')
  expect(texts(list).slice(0, 2).join('|')).toBe('BUGS|  1–4 of 6')
  expect(isList('bugs') && !!find(tree, 'hit-bugs')).toBe(true)                    // a list: a click selects it
  const row = must(list, 'bugs1')
  const n = findAll(row, 'Text')[0]
  expect([said(n), n?.props?.color, n?.props?.bold]).toEqual([' 2  ', 'permission', true])
  expect(findAll(row, 'Raster')[0]?.props).toMatchObject({ key: 'shine-bugs', columns: 12 })
  expect(moving.find((m) => m.key === 'shine-bugs')?.draw).toEqual({ kind: 'shimmer', text: 'Bug number 2', live: true })
  expect(find(list, 'bugs-m0')).toBeUndefined()                                   // its inbox items are in the list (progress.py)
  expect(findAll(must(board(queueBuilding(RUNNING), 140), 'next0'), 'Raster')[0]?.props?.key).toBe('shine-next')   // Next up's too
  const p = PALETTES.dark
  expect(shimmerCells('Bug', p, 0).map((c) => rgb(c[1]!))).toEqual([rgb(p.blue), rgb(p.blue), rgb(p.blue)])   // still: plain blue
  expect(shimmerCells('Bug number 2', p, 6).some((c) => rgb(c[1]!) !== rgb(p.blue))).toBe(true)
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'shine-bugs' }))?.type).toBe('Raster')
  await ui.press({ key: 'b-down' })
  await has(ui, 'Bug number 5')
})
