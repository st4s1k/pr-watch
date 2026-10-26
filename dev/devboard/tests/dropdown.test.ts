// The board's own dropdowns (ui/Dropdown.tsx), in place of Claude Code's Select: a click on its face opens its list
// over the card, nothing moves; a click on an option picks it and shuts the list; a click outside, another button, its
// face again, the focus ring leaving it or Escape shuts it; near the pane's bottom it opens upward; no Select is left.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { NUMBER, UP } from '../hooks/gatebox.tsx'
import type { BoardData, QueueItem } from '../hooks/model.ts'
import { listAt } from '../hooks/dropdown.ts'
import { place, type Node } from '../hooks/layout.ts'
import { board as pane, closes, openDropdown, ringMoved, view } from '../hooks/state.ts'
import { LONG, RUNNING } from './fixtures.ts'
import { board, click, drawBoard, drawn, face, findAll, must, opened, said, stubs, type Ui } from './kit.tsx'

const items = (n: number): QueueItem[] =>
  Array.from({ length: n }, (_, i) => ({ n: i + 1, title: 'Item ' + (i + 1), size: 'S', kind: 'polish', building: false }))
const TWENTY: BoardData = { ...LONG, queue: { ...LONG.queue!, next: items(20), count: 20 } }
const COLS = 140
const WIDTH = COLS - 4                                  // the board's, the pane's room aside

const tree = async (ui: Ui) => (await ui.drawn()) as unknown as Node
const at = (t: Node, key: string) => {
  const p = place(must(t, 'board'), WIDTH, key)
  return p && { top: p.top, left: p.left, width: p.width, height: p.height }
}
const markers = (t: Node) => findAll(t, 'Box').filter((b) => /^row-\d+$/.test(String(b.props?.key))).length   // the pane's rows
const isOpen = async (ui: Ui) => !!(await ui.find({ key: 'dropdown' }))

test('a click on a queue card\'s "4 ▾" opens its list over the card, nothing moves; a click on an option picks it and shuts it', async ($, on) => {
  stubs(on, [TWENTY])
  const ui = await opened($, COLS)
  const shut = await tree(ui)
  const where = (t: Node) => ({ card: at(t, 'queue'), below: at(t, 'bug-flight'), rows: markers(t), text: said(t) })
  const before = where(shut)
  await ui.press({ key: 'rows-queue' })
  const open = await tree(ui)
  expect(face(must(open, 'rows-queue'))).toBe('4 ▴')
  expect(where(open)).toEqual(before)                                                  // the card as tall, nothing moved
  const list = must(open, 'dropdown')
  const faceAt = at(open, 'rows-queue')!
  expect(list.props).toMatchObject({ position: 'absolute', left: faceAt.left })
  expect([faceAt.top + 1, faceAt.top - 5]).toContain(list.props?.top)               // right under its face; over it where the pane ends below
  expect(findAll(list, 'Button').map((b) => [b.props?.label, b.props?.plain])).toEqual([[' ✓ 4   ', true], ['   6   ', true],
    ['   8   ', true], ['   10  ', true], ['   all ', true]])                            // each as wide as the list: nothing shows through
  expect(must(open, 'pad').children?.map((c) => (typeof c === 'string' ? c : c.props?.key)).at(-1)).toBe('dropdown')   // over everything
  await ui.press({ key: 'rows-queue:6' })
  expect(await isOpen(ui)).toBe(false)
  expect(face(must(await tree(ui), 'rows-queue'))).toBe('6 ▾')
  expect(await drawn(ui, 'queue')).toMatch(/ 1 +Item 1 .* 6 +Item 6 +S · polish$/)
})

test('a click outside (a card, the gate\'s box), another button, another dropdown or its face again shuts the list; nothing is picked', async ($, on) => {
  stubs(on, [TWENTY])
  const ui = await opened($, COLS)
  await ui.press({ key: 'rows-queue' })
  await click(ui, 'usage-calm')                                                             // a plain card: its hit layer
  expect(await isOpen(ui)).toBe(false)
  await ui.press({ key: 'rows-queue' })
  await ui.pointer({ type: 'down', x: UP - NUMBER, y: 0, button: 'left', in: 'gate-box' })   // the gate's box (its ▲): a Client of its own
  expect(await isOpen(ui)).toBe(false)
  await ui.press({ key: 'rows-queue' })
  await ui.press({ key: 'rows-queue' })
  expect(await isOpen(ui)).toBe(false)
  await ui.press({ key: 'rows-queue' })
  await ui.press({ key: 'q-down' })                                                    // its card's ▼
  expect(await isOpen(ui)).toBe(false)
  await ui.press({ key: 'rows-queue' })
  await ui.press({ key: 'rows-bugs' })                                                 // one open at a time
  const t = await tree(ui)
  const lists = findAll(t, 'Box').filter((b) => b.props?.key === 'dropdown').length     // where it lies (under or over its face) is the next tests'
  expect([face(must(t, 'rows-queue')), face(must(t, 'rows-bugs')), lists]).toEqual(['4 ▾', '4 ▴', 1])
  expect(await drawn(ui, 'queue')).toMatch(/ 5 +Item 5 .* 8 +Item 8 +S · polish$/)   // 4 still: ▼ moved it by 4
})

test('the runners\' model opens over the lines under it, /model\'s five rows with their notes; a click on an option picks it', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, COLS)
  const below = at(await tree(ui), 'set-bugs-plan-line')
  await ui.press({ key: 'set-runner-build-model' })
  const t = await tree(ui)
  expect(at(t, 'set-bugs-plan-line')).toEqual(below)
  const rows = findAll(must(t, 'dropdown'), 'Button')
  expect(rows.map((b) => String(b.props?.label).replace(/ +/g, ' ').trim())).toEqual([
    'Default (recommended) Opus 5.5 · Best for everyday, complex tasks', 'Opus Opus 5.5 · Best for everyday, complex tasks',
    'Fable Fable 5.1 · Most capable for your hardest and longest-running tasks', '✓ Sonnet Sonnet 5.5 · Efficient for routine tasks',
    'Haiku Haiku 5.5 · Fastest for quick answers'])                                                // the build line's pick: Sonnet
  const dim = findAll(rows[2]!, 'Text')
  expect(dim.map((x) => [x.props?.dimColor, String(x.children?.[0] ?? '').trim()])).toEqual([[true, 'Fable 5.1 · Most capable for your hardest and longest-running tasks']])
  await ui.press({ key: 'set-runner-build-model:opus' })
  expect(face(must(await tree(ui), 'set-runner-build-model'))).toBe('Opus 5.5 ▾')
  expect(await isOpen(ui)).toBe(false)
})

test('narrow, the model list is no wider than the board', () => {
  const { list } = drawBoard(RUNNING, 60, { open: 'set-runner-build-model' })
  expect(list!.width).toBeLessThanOrEqual(60)
})

test('Escape shuts an open dropdown first, then lets a selected list go, then closes the board', () => {
  pane.isOpen = true
  view.open = { id: 'rows-queue', value: '4' }
  view.selected = 'queue'
  expect([closes('devboard', true), view.open, view.selected, pane.isOpen]).toEqual([false, null, 'queue', true])
  expect([closes('devboard', true), view.selected, pane.isOpen]).toEqual([false, null, true])
  expect([closes('devboard', true), pane.isOpen]).toEqual([true, false])
  pane.isOpen = true
  view.open = { id: 'rows-queue', value: '4' }
  expect([closes('devboard', false), view.open, pane.isOpen]).toEqual([true, null, false])   // not the person's: at once
})

test('a face opens its list and shuts the one open; the ring moved off it by the person shuts it', () => {
  view.selected = 'bugs'
  openDropdown('rows-queue', '4')
  expect([view.open, view.selected]).toEqual([{ id: 'rows-queue', value: '4' }, null])  // a selected list lets go
  openDropdown('set-runner-build-model', 'opus')
  expect(view.open).toEqual({ id: 'set-runner-build-model', value: 'opus' })
  expect([ringMoved('set-runner-build-model:sonnet', true), ringMoved('set-runner-build-model', true), ringMoved('pause', false)]).toEqual([false, false, false])
  expect([ringMoved('pause', true), view.open]).toEqual([true, null])                // off it: shut
  openDropdown('rows-queue', '4')
  expect([ringMoved(undefined, true), view.open]).toEqual([true, null])              // one of the engine's own stops
  openDropdown('rows-queue', '4')
  openDropdown('rows-queue', '4')
  expect(view.open).toBe(null)                                                         // its face again
})

test('near the window\'s bottom the list opens upward; never past the board\'s right edge', () => {
  const laid = board(TWENTY, WIDTH)
  const f = place(laid, WIDTH, 'rows-queue')!
  const size = { rows: 5, width: 7 }
  expect(listAt(laid, WIDTH, 'rows-queue', size, { offset: 0, rows: f.top + 30, pad: 1 })).toEqual({ top: f.top + 1, left: f.left, up: false })
  expect(listAt(laid, WIDTH, 'rows-queue', size, { offset: 0, rows: f.top + 4, pad: 1 })).toEqual({ top: f.top - 5, left: f.left, up: true })
  expect(listAt(laid, WIDTH, 'rows-queue', size, { offset: f.top + 1, rows: 4, pad: 1 })?.up).toBe(false)   // its face the window's top
  expect(listAt(laid, WIDTH, 'rows-queue', { rows: 5, width: 100 }, { offset: 0, rows: f.top + 30, pad: 1 })?.left).toBe(WIDTH - 100)
  expect(listAt(laid, WIDTH, 'nothing', size, { offset: 0, rows: f.top + 30, pad: 1 })).toBe(null)
  for (const cols of [60, 80, 140]) {                                                  // every dropdown's list fits the board
    for (const id of ['rows-queue', 'rows-bugs', 'set-runner-build-model', 'set-tools-build-effort']) {
      const { tree: t, list } = drawBoard({ ...TWENTY, default_model: { '': 'Opus 5.5 with a long name', bugs: '', tools: '' } }, cols,
        { open: id })
      const p = listAt(t, cols, id, { rows: list!.options.length, width: list!.width }, { offset: 0, rows: f.top + 30, pad: 1 })!
      expect([id, cols, p.left >= 0 && p.left + list!.width <= cols]).toEqual([id, cols, true])
    }
  }
})

test('no Select is left in the board: every dropdown is the board\'s own', () => {
  for (const cols of [60, 140]) {
    const t = board({ ...TWENTY, tools: RUNNING.tools }, cols, { tools: true, sessions: true, log: true, open: 'rows-queue' })
    expect(findAll(t, 'Select')).toEqual([])
    expect(['rows-queue', 'rows-bugs', 'set-runner-build-model', 'set-runner-build-effort'].map((k) => must(t, k).type)).toEqual(['Button', 'Button', 'Button', 'Button'])
  }
})
