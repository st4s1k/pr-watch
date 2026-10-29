// The lists that scroll (Queue, Bugs, Tools, Released) and the hit layers: a click selects a list, its keys and the wheel
// move it; a click anywhere else lets it go; with none selected the keys move the board.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { NUMBER, UP } from '../hooks/gatebox.tsx'
import { boardRow, place, STEP_MS, wheel } from '../hooks/layout.ts'
import { isList } from '../hooks/lists.ts'
import { shimmerCells } from '../hooks/paint.ts'
import { PALETTES } from '../hooks/palette.ts'
import { LAYER } from '../hooks/ui/layers.tsx'
import { BUGS_BUILDING, LONG, queueBuilding, releases, RUNNING, SHIPPING } from './fixtures.ts'
import { board, click, drawBoard, drawn, edge, find, findAll, has, must, opened, rgb, said, stubs, texts } from './kit.tsx'

test('Queue holds the whole queue four at a time, numbered, its counts in its title; ▲ ▼ move it, and stop at the ends', async ($, on) => {
  const first = (top: number) => said(must(board(LONG, 80, { tops: { queue: top } }), 'queue0'))
  expect(texts(must(board(LONG, 80), 'queue')).slice(0, 4).join('|')).toBe('▾ |QUEUE|  |10 waiting')
  expect([first(0), first(4), first(99)].map((t) => t.slice(0, 10))).toEqual([' 1  Item 1', ' 5  Item 5', ' 7  Item 7'])
  expect(texts(must(board(RUNNING, 80), 'queue')).slice(0, 4).join('|')).toBe('▾ |QUEUE|  |3 waiting')
  stubs(on, [LONG])
  const ui = await opened($, 80)
  await ui.press({ key: 'q-down' })                                      // its ▲ ▼, drawn over its hit layer
  await has(ui, 'Item 5')
  await ui.press({ key: 'q-up' })
  await ui.press({ key: 'q-up' })
  await has(ui, 'Item 1')
})

test('a click in a list selects it, highlighted; then its keys scroll it a row or a page; one list at a time', async ($, on) => {
  stubs(on, [{ ...LONG, bugs: BUGS_BUILDING, releases: releases(30) }])                  // more than Released shows
  const ui = await opened($, 140)
  expect(await edge(ui, 'queue')).toBeUndefined()
  await click(ui, 'queue')
  expect(await edge(ui, 'queue')).toBe('#93a5ff')                                         // the board's blue
  expect((await ui.find({ key: 'queue' }))?.props.backgroundColor).toBe(undefined)
  await ui.key({ key: 'down', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/10 waiting4 ▾▲▼2–5 of 10 +2 +Item 2/)                  // its dropdown, its ▲ ▼ in its title line
  await ui.key({ key: 'pagedown', in: 'hit-queue' })
  await ui.key({ key: 'pagedown', in: 'hit-queue' })
  expect(await drawn(ui, 'queue')).toMatch(/10 waiting4 ▾▲▼7–10 of 10 +7 +Item 7.*10 +Item 10/)           // stops at the bottom
  await click(ui, 'released')
  expect(await edge(ui, 'released')).toBe('#93a5ff')
  expect(await edge(ui, 'queue')).toBeUndefined()                                         // one at a time
  await ui.key({ key: 'down', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(/2–\d+ of 30.*v1\.72\.30/)
  await ui.press({ key: 'log' })                                                         // a button lets it go
  expect(await edge(ui, 'released')).toBeUndefined()
})

test('a click anywhere but the selected list lets it go: the background, a plain card, a line, another list', async ($, on) => {
  stubs(on, [{ ...LONG, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  for (const elsewhere of ['bg-root', 'flight', 'usage-calm', 'group-tests-title', 'waiting', 'now', 'settings-edge', 'head', 'bg-board']) {
    await click(ui, 'queue')
    expect(await edge(ui, 'queue')).toBe('#93a5ff')
    await click(ui, elsewhere)
    expect([elsewhere, await edge(ui, 'queue')]).toEqual([elsewhere, undefined])
  }
  await click(ui, 'queue')
  await click(ui, 'queue')                                                                // a second click keeps it
  expect(await edge(ui, 'queue')).toBe('#93a5ff')
  await click(ui, 'bugs')                                                                // another list takes it
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
  await ui.pointer({ type: 'down', x: UP - NUMBER, y: 0, button: 'left', in: 'gate-box' })   // the gate's box too (its ▲)
  expect(await edge(ui, 'bugs')).toBeUndefined()
  await click(ui, 'queue')
  await ui.press({ key: 'b-down' })                                                      // a list's ▲ ▼ select that list
  expect([await edge(ui, 'queue'), await edge(ui, 'bugs')]).toEqual([undefined, '#93a5ff'])
})

test('every card and line has a hit layer over it; buttons and the gate box lie over the hit layers', async ($, on) => {
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  type Kid = { type: string; props: Record<string, unknown>; children: Kid[] }
  const kids = async (key: string) => (await ui.find({ key }))?.children as unknown as Kid[]
  for (const key of ['flight', 'bug-flight', 'usage-calm', 'waiting', 'sessions', 'head', 'now']) {
    const over = (await kids('w-' + key))[1]
    expect([key, over?.children[0]?.props.key]).toEqual([key, 'hit-' + key])
    expect(over?.props.position).toBe('absolute')
  }
  for (const key of ['queue', 'bugs', 'released']) {   // a list's card: one under it, one over its rows, one over its title's words
    expect([(await kids('w-' + key))[0]?.children[0]?.props.key, (await kids(key + '-rows')).at(-1)?.children[0]?.props.key,
      (await kids(key + '-words')).at(-1)?.children[0]?.props.key]).toEqual(['hit-' + key + '-edge', 'hit-' + key, 'hit-' + key + '-title'])
    const head = await kids(key + '-head')
    expect([head.slice(0, 2).map((k) => k.type), head.filter((k) => k.props.position === 'absolute')]).toEqual([['Box', 'Button'], []])   // no layer over it
  }
  for (const g of ['group-features', 'group-tests']) {   // a lane's heading: one over its words only, its buttons outside it
    const head = await kids(g + '-head')
    expect([(await kids(g + '-words')).at(-1)?.children[0]?.props.key, head.filter((k) => k.props.position === 'absolute')]).toEqual(['hit-' + g + '-title', []])
  }
  for (const key of ['runners', 'settings']) {   // a card holding cards or dropdowns: one under it, one over its title's words
    expect([(await kids('w-' + key))[0]?.children[0]?.props.key, (await kids(key + '-words')).at(-1)?.children[0]?.props.key])
      .toEqual(['hit-' + key + '-edge', 'hit-' + key + '-title'])
  }
  const runners = await kids('runners-head')                                  // Pause and Stop in their place, no layer over them
  expect([runners.map((k) => k.type), runners.filter((k) => k.props.position === 'absolute')]).toEqual([['Box', 'Button', 'Button'], []])
  expect((await kids('w-head')).filter((k) => k.props.position === 'absolute').map((k) => k.props.key)).toEqual([LAYER + 'head'])   // no buttons
  const usage = (await ui.find({ key: 'w-usage-calm' }))?.children as { children: { props: Record<string, unknown> }[] }[]
  expect(usage.map((l) => l.children?.[0]?.props.key).filter((k) => /-box$/.test(String(k)))).toEqual(['gate-box', 'gap-box', 'pstart-box', 'corner-box'])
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
  const laid = board({ ...LONG, bugs: { ...BUGS_BUILDING } }, 80, { tops: { queue: 0, bugs: 0 } })
  const box = place(laid, 80, 'queue')!
  const pad = { x: 2, y: 1 }
  const over = { row: box.top + 3 + pad.y, column: box.left + 5 + pad.x }
  const lists = { queue: { n: 10, rows: 4 }, bugs: { n: 6, rows: 4 }, testfix: { n: 0, rows: 4 }, tools: { n: 2, rows: 4 }, released: { n: 2, rows: 3 }, done: { n: 0, rows: 4 },
    queueDone: { n: 0, rows: 4 }, bugsDone: { n: 0, rows: 4 }, testfixDone: { n: 0, rows: 4 }, queueParked: { n: 0, rows: 4 },
    bugsParked: { n: 0, rows: 4 }, testfixParked: { n: 0, rows: 4 }, toolsParked: { n: 0, rows: 4 },
    rust: { n: 0, rows: 4 }, rustDone: { n: 0, rows: 4 }, rustParked: { n: 0, rows: 4 } }
  const base = { board: laid, cols: 80, offset: 0, pad, lists, now: 1000, last: 0 }
  const at = (tops: object, by: number, now = 1000, last = 0, selected: 'queue' | 'bugs' | null = 'queue') =>
    wheel({ ...base, pointer: over, tops, by, now, last, selected })
  expect(at({ queue: 0 }, 1, 1000, 0, null)).toBe(null)                           // nothing selected: the pane scrolls
  expect(at({ queue: 0 }, 1, 1000, 0, 'bugs')).toBe(null)                         // another list selected: the pane too
  expect(wheel({ ...base, tops: { queue: 0 }, by: 1, selected: 'queue' })).toEqual({ key: 'queue', to: 1 })    // an arrow
  expect(wheel({ ...base, tops: { queue: 0 }, by: 20, selected: 'queue' })).toEqual({ key: 'queue', to: 4 })   // a page
  expect(wheel({ ...base, tops: { queue: 6 }, by: 1, selected: 'queue' })).toEqual({ key: 'queue', to: 6 })    // its end
  expect(at({ queue: 0 }, 1)).toEqual({ key: 'queue', to: 1 })
  expect(at({ queue: 0 }, 5)).toEqual({ key: 'queue', to: 1 })                    // a crowd of ticks is still one row
  expect(at({ queue: 3 }, -4)).toEqual({ key: 'queue', to: 2 })
  expect(at({ queue: 0 }, 1, 1000, 1000 - STEP_MS + 1)).toEqual({ key: 'queue', to: 0 })   // too soon after the last move
  expect(at({ queue: 0 }, -1)).toEqual({ key: 'queue', to: 0 })                   // at the top: the list keeps the tick
  expect(at({ queue: 6 }, 1)).toEqual({ key: 'queue', to: 6 })                    // at the bottom too
  expect(wheel({ ...base, pointer: { ...over, row: over.row - 10 }, offset: 10, tops: { queue: 0 }, by: 1, selected: 'queue' })).toEqual({ key: 'queue', to: 1 })
  const bugs = place(laid, 80, 'bugs')!
  const overBugs = { row: bugs.top + 2 + pad.y, column: bugs.left + 3 + pad.x }
  expect(wheel({ ...base, pointer: overBugs, tops: { bugs: 0 }, by: 1, selected: 'bugs' })).toEqual({ key: 'bugs', to: 1 })
  expect(wheel({ ...base, pointer: overBugs, lists: { ...lists, bugs: { n: 3, rows: 4 } }, tops: {}, by: 1, selected: 'bugs' })).toBe(null)   // shown whole
  expect(wheel({ ...base, pointer: overBugs, tops: {}, by: 1, selected: 'queue' })).toBe(null)   // over Bugs while Next up is selected
  const flight = place(laid, 80, 'flight')!
  expect(wheel({ ...base, pointer: { row: flight.top + 1 + pad.y, column: flight.left + 3 + pad.x }, tops: {}, by: 1, selected: 'queue' })).toBe(null)
})

test('Bugs: its counts, its first row the bug being built (a spinner, its title in the running blue with a light along it, "building"), the rest numbered from 1', async ($, on) => {
  const { tree, moving } = drawBoard({ ...SHIPPING, bugs: BUGS_BUILDING }, 140)
  const list = must(tree, 'bugs')
  expect(texts(list).slice(0, 4).join('|')).toBe('▾ |QUEUE|  |1 building · 5 waiting')
  expect(isList('bugs') && !!find(tree, 'hit-bugs')).toBe(true)                    // a list: a click selects it
  const row = must(list, 'bugs0')
  expect(findAll(row, 'Raster').map((r) => r.props?.key)).toEqual(['spin-bugs', 'shine-bugs'])
  expect(moving.find((m) => m.key === 'spin-bugs')?.draw).toEqual({ kind: 'spin' })
  expect(findAll(row, 'Raster')[1]?.props).toMatchObject({ columns: 12 })
  expect(findAll(row, 'Text').map((t) => [said(t).trim(), t.props?.color]).filter(([t]) => t).at(-1)).toEqual(['building', 'permission'])
  expect(said(must(list, 'bugs1'))).toMatch(/^ 1  Bug number 3 +S · bug *$/)
  expect(moving.find((m) => m.key === 'shine-bugs')?.draw).toEqual({ kind: 'shimmer', text: 'Bug number 2', live: true })
  expect(find(list, 'bugs-m0')).toBeUndefined()                                   // its inbox items are in the list (progress.py)
  expect(findAll(must(board(queueBuilding(RUNNING), 140), 'queue0'), 'Raster')[1]?.props?.key).toBe('shine-queue')   // Queue's too
  const p = PALETTES.dark
  expect(shimmerCells('Bug', p, 0).map((c) => rgb(c[1]!))).toEqual([rgb(p.blue), rgb(p.blue), rgb(p.blue)])   // still: plain blue
  expect(shimmerCells('Bug number 2', p, 6).some((c) => rgb(c[1]!) !== rgb(p.blue))).toBe(true)
  stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'shine-bugs' }))?.type).toBe('Raster')
  await ui.press({ key: 'b-down' })
  await has(ui, 'Bug number 6')
})
