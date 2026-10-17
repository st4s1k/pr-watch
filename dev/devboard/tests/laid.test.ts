// A redraw that only scrolled the pane keeps the board laid out and cuts a new window from it (laid.ts); a change in
// anything the board is drawn from lays it out again. The plugin runs its own copy of the modules, so laid.ts is
// tested here on its own; the pane's tests check what a scrolled window then shows.
import { expect } from 'claude-code/testing'
import type { RenderElement } from 'claude-code'
import { test } from './test.ts'
import { forgetLaid, laidFor } from '../hooks/laid.ts'
import { PALETTES } from '../hooks/palette.ts'
import { board, look, view } from '../hooks/state.ts'
import type { Drawing } from '../hooks/ui/context.ts'
import { LONG, RUNNING, SHIPPING } from './fixtures.ts'
import { clickTitle, drawn, has, opened, scrollTo, stubs } from './kit.tsx'

// Each laying out counted; as it draws, it notes what moves (and draws it) and that a border pulses, as the board does
function counted() {
  const n = { drawn: 0 }
  const layOut = (d: Drawing) => () => {
    n.drawn += 1
    d.moving.push({ key: 'journey', draw: { kind: 'dot' } as never, columns: 3 })
    d.pulsing = true
    const journey = { type: 'Raster', props: { key: 'journey' }, children: [] }
    return { type: 'Box', props: { key: 'board-' + n.drawn }, children: [journey] } as unknown as RenderElement
  }
  return { n, layOut }
}
const drawingWith = (more: Partial<Drawing> = {}): Drawing => ({ el: {} as Drawing['el'], terminal: true, palette: PALETTES.dark, frame: 0,
  moves: true, moving: [], pulsing: false, dropdowns: { open: null, onOpen: () => {}, list: null }, ...more })

// Puts the pane's state back after each test (the test's own copy of it)
function keeping(body: () => void) {
  const saved = { board: { ...board }, look: { ...look }, view: { ...view, toggles: { ...view.toggles }, folds: { ...view.folds }, tops: { ...view.tops } } }
  try {
    forgetLaid()
    board.data = RUNNING
    body()
  } finally {
    Object.assign(board, saved.board)
    Object.assign(look, saved.look)
    Object.assign(view, saved.view)
    forgetLaid()
  }
}

test('a redraw with only a new offset does not lay the board out again: the board, what moves and pulses are kept', () => keeping(() => {
  const { n, layOut } = counted()
  const d = drawingWith()
  const first = laidFor(136, d, layOut(d))
  expect([n.drawn, first.moving.length, first.pulsing, view.laidCols]).toEqual([1, 1, true, 136])
  for (const offset of [3, 17, 40, 0]) {
    view.paneOffset = offset
    view.bodyRows = 30
    const again = drawingWith()                                             // each redraw's own drawing, nothing drawn in it yet
    expect(laidFor(136, again, layOut(again))).toBe(first)
  }
  expect(n.drawn).toBe(1)
}))

test('each part of what the board is drawn from lays it out again, then keeps it', () => keeping(() => {
  const { n, layOut } = counted()
  let more: Partial<Drawing> = {}
  const lay = (width = 136) => {
    const d = drawingWith(more)
    return laidFor(width, d, layOut(d))
  }
  lay()
  const changes: [string, () => void][] = [
    ['the read', () => { board.data = { ...RUNNING } }],
    ['why it failed', () => { board.problem = 'Could not read' }],
    ['a fold', () => { view.folds.errors = false }],
    ['a card a button opened', () => { view.toggles.log = true }],
    ['a list\'s first row', () => { view.tops.queue = 2 }],
    ['the list selected', () => { view.selected = 'bugs' }],
    ['a pick', () => { view.picks = { ...view.picks, queue: '8' } }],
    ['a notification kept', () => { board.notes = [{ key: 'k', text: 'Released v1.72.4', at: 1 }] }],
    ['the model versions', () => { board.data = { ...RUNNING, model_versions: { opus: { version: 'Opus 6' } } } }],
    ['the version just updated to', () => { board.updated = { version: '1.4.0', reads: 0 } }],
    ['the surface', () => { look.surface = 'desktop' }],
    ['the theme', () => { look.theme = 'light' }],
    ['the open dropdown', () => { more = { ...more, dropdowns: { open: 'rows-queue', onOpen: () => {}, list: null } } }],
    ['the motion frame', () => { more = { ...more, frame: 2 } }],
    ['pictures', () => { more = { ...more, pictures: true } }],
  ]
  for (const [part, change] of changes) {
    const before = n.drawn
    change()
    lay()
    lay()
    expect([part, n.drawn]).toEqual([part, before + 1])
  }
  lay(120)
  expect(['the width', n.drawn, view.laidCols]).toEqual(['the width', changes.length + 2, 120])
}))

test('the sessions opened while the pane is scrolled show at once, and stay open as it scrolls on', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  await scrollTo(ui, 12)
  await clickTitle(ui, 'sessions')
  expect([await drawn(ui, 'sessions-h'), !!(await ui.find({ key: 'end-99104' }))]).toEqual([expect.stringMatching(/^▾ SESSIONS/), true])
  for (const offset of [30, 4, 0]) {
    await scrollTo(ui, offset)
    expect([offset, !!(await ui.find({ key: 'end-99104' }))]).toEqual([offset, true])
  }
})

test('a new read shows in the scrolled window: the board is laid out again', async ($, on) => {
  const { clock } = stubs(on, [RUNNING, SHIPPING], { still: true })
  const ui = await opened($, 140)
  await scrollTo(ui, 4)
  expect(await ui.find({ type: 'Text', text: 'scripts parse' })).toBeUndefined()
  await clock.advance(5000)                                                  // the open pane's next read
  await has(ui, 'scripts parse')
})

test('an open dropdown\'s list stays drawn as the pane scrolls, and a pick in it still works', async ($, on) => {
  stubs(on, [LONG])
  const ui = await opened($, 140)
  await ui.press({ key: 'rows-queue' })
  for (const offset of [2, 6, 0]) {
    await scrollTo(ui, offset)
    expect([offset, !!(await ui.find({ key: 'dropdown' }))]).toEqual([offset, true])
  }
  await ui.press({ key: 'rows-queue:6' })
  expect(await ui.find({ key: 'dropdown' })).toBeUndefined()
  expect((await ui.find({ type: 'Button', key: 'rows-queue' }))?.props.label).toBe('6 ▾')
})
