// Released shows 3 releases at any width, no blank rows; its ▲ ▼, the wheel and the keys move by that many.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { drawnRows } from '../hooks/fit.ts'
import type { Node } from '../hooks/layout.ts'
import { FILLED, releases } from './fixtures.ts'
import { board, click, drawn, find, must, opened, said, stubs } from './kit.tsx'

const rowsOf = (b: Node) => Array.from({ length: 30 }, (_, k) => find(must(b, 'released'), 'r' + k)).filter(Boolean).length

test('Released shows 3 in the one column, narrow or wide', () => {
  for (const cols of [95, 140]) {
    const b = board(FILLED, cols)
    expect([rowsOf(b), drawnRows(b).released]).toEqual([3, 3])
    expect([said(must(b, 'released-h')).trim(), said(must(b, 'released-about'))]).toEqual(['▾ RELEASED  1 new', '1–3 of 40'])
  }
})

test('its ▲ ▼ and keys move it by the rows it shows, and stop at its end', async ($, on) => {
  stubs(on, [{ ...FILLED, releases: releases(80) }])
  const ui = await opened($, 140)
  const rows = Number(/1–(\d+) of 80/.exec(await drawn(ui, 'released'))?.[1])
  expect(rows).toBe(3)
  await ui.press({ key: 'r-down' })                                  // a page: as many as it shows
  expect(await drawn(ui, 'released')).toMatch(new RegExp((rows + 1) + '–' + 2 * rows + ' of 80'))
  await click(ui, 'released')
  await ui.key({ key: 'up', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(new RegExp(rows + '–' + (2 * rows - 1) + ' of 80'))
  for (let i = 0; i < 30; i++) await ui.key({ key: 'pagedown', in: 'hit-released' })
  expect(await drawn(ui, 'released')).toMatch(new RegExp((81 - rows) + '–80 of 80'))   // its last page, full
})
