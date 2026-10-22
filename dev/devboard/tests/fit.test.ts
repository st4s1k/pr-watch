// Released fills the side column, wide: as many releases as reach the bottom of the left column, never fewer than 3, no
// blank rows; its ▲ ▼, the wheel and the keys move by that many. Narrow, three as before.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { drawnRows, fitRows, releasedRows } from '../hooks/fit.ts'
import { place, type Node } from '../hooks/layout.ts'
import { FILLED, MANY_RELEASES, releases, SHIPPING } from './fixtures.ts'
import { board, click, drawn, find, must, opened, said, stubs } from './kit.tsx'

const box = (height: number): Node => ({ type: 'Box', props: { height } })
const rowsOf = (b: Node) => Array.from({ length: 30 }, (_, k) => find(must(b, 'released'), 'r' + k)).filter(Boolean).length

test('a left column 8 lines taller than the side gives Released those lines as rows; a taller side column gives 3', () => {
  const least = 4 + 2 * 3                                            // Released at its least: border, title, the line under it, 3 releases
  expect(releasedRows(box(6 + 9 + least + 8), [box(6), box(9)])).toBe(3 + 4)   // Tests job 6 lines, Usage 9
  expect(releasedRows(box(6 + 9 + least + 1), [box(6), box(9)])).toBe(3)        // a line is no release: none added
  expect(releasedRows(box(10), [box(6), box(9)])).toBe(3)
  expect([fitRows(14, 2, 3), fitRows(4, 2, 3)]).toEqual([7, 3])
})

test('wide: Released under Usage fills down to the bottom of the left column, its two queues in it, no blank rows', () => {
  const b = board(FILLED, 140)
  const h = (key: string) => place(b, 140, key)!.height
  const rows = Math.floor((h('main') - h('tests') - h('usage') - 4) / 2)
  expect(rows).toBeGreaterThan(3)
  expect(rowsOf(b)).toBe(rows)
  expect(h('released')).toBe(4 + 2 * rows)                           // as tall as what it shows
  expect(h('main') - h('side')).toBeLessThan(2)                     // ends level, or a line short of a release
  expect(drawnRows(b).released).toBe(rows)                         // what the scroll moves by
  expect(said(must(b, 'released-h'))).toBe('▾ RELEASED')                  // beside its dropdown and ▲ ▼: no words
  expect(said(must(b, 'released-about'))).toMatch(new RegExp(' 1–' + rows + ' of 40$'))   // the line under it: where it is
  const wider = board(FILLED, 160)
  expect(said(must(wider, 'released-about'))).toBe('1 new since you last looked · 1–' + rowsOf(wider) + ' of 40')
})

test('wide: a side column taller than the left shows 3; fewer releases than room, only those', () => {
  const short = { ...SHIPPING, flight: null, queue: { ...SHIPPING.queue!, next: [], count: 0 }, bugs: null }   // nothing builds or waits
  const tall = board({ ...short, releases: MANY_RELEASES }, 140)
  expect(place(tall, 140, 'side')!.height).toBeGreaterThan(place(tall, 140, 'main')!.height)
  expect([rowsOf(tall), drawnRows(tall).released]).toEqual([3, 3])
  const few = board({ ...FILLED, releases: MANY_RELEASES.slice(0, 2) }, 140)
  expect(rowsOf(few)).toBe(2)
  expect(place(few, 140, 'released')!.height).toBe(4 + 2 * 2)      // two releases show whole; the line under the title says one is new
})

test('narrow: Released shows 3 in the one column, as before', () => {
  const b = board(FILLED, 95)
  expect([rowsOf(b), drawnRows(b).released]).toEqual([3, 3])
  expect(said(must(b, 'released-about'))).toMatch(/^1 new since you last looked · 1–3 of 40/)
})

test('its ▲ ▼ and keys move it by the rows it shows, and stop at its end', async ($, on) => {
  stubs(on, [{ ...FILLED, releases: releases(80) }])                  // more than two pages of the rows a tall board gives it
  const ui = await opened($, 140)
  const rows = Number(/1–(\d+) of 80/.exec(await drawn(ui, 'released'))?.[1])
  expect(rows).toBeGreaterThan(3)
  await ui.press({ key: 'r-down' })                                  // a page: as many as it shows
  expect(await drawn(ui, 'released')).toMatch(new RegExp((rows + 1) + '–' + 2 * rows + ' of 80'))
  await click(ui, 'released')
  await ui.key({ key: 'up', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(new RegExp(rows + '–' + (2 * rows - 1) + ' of 80'))
  for (let i = 0; i < 8; i++) await ui.key({ key: 'pagedown', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(new RegExp((81 - rows) + '–80 of 80'))   // its last page, full
})
