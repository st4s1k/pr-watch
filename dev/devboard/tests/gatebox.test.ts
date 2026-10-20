// The gate's box (bare, no switch: components/BuildsMay.tsx gives each choice its own number) as an edit field (the maintainer, 2026-10-15: "all controls that have arrows for
// incrementing/decrementing numbers should be editable <editable number only> % ^v"): a click on the number starts an
// edit, digits only, three at most; Enter, the pointer leaving or ▲ ▼ keep it (▲ ▼ a step from it), Escape drops it;
// the box as wide whatever it shows, so the % and ▲ ▼ never move.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { BARE, DOWN, NUMBER, UP } from '../hooks/gatebox.tsx'
import { asNode, textOf } from '../hooks/layout.ts'
import { RUNNING } from './fixtures.ts'
import { GATE, opened, stubs, type Ui } from './kit.tsx'

const [AT, TOP] = [0, UP - NUMBER]                                                // the number's column, ▲'s (▼ the next)
const json = (points: number) => JSON.stringify({ mode: 'calendar', points, budget: 40, keep: 20, keep_day: 8, rate: 5, start: 5, under: 5, pause_start: 2, corner: 1, free_day: 5, free_hour: 17 })   // gate.json whole
const U = { ...RUNNING, usage: { ...RUNNING.usage!, gate_points: 5 } }
const shown = async (ui: Ui) => textOf(asNode(await ui.drawn({ in: 'gate-box' })))
const down = (ui: Ui, x: number) => ui.pointer({ type: 'down', x, y: 0, button: 'left', in: 'gate-box' })
const keys = async (ui: Ui, ...ks: string[]) => {
  for (const key of ks) await ui.key({ key, in: 'gate-box' })
}

test('a click on the number edits it: digits typed, Enter keeps them; the box never changes width', async ($, on) => {
  const { calls, clock } = stubs(on, [U])
  const ui = await opened($, 140)
  const faces = [await shown(ui)]
  expect(faces[0]).toBe('  5 % ▲▼ ')
  await down(ui, AT + 1)
  faces.push(await shown(ui))
  expect(faces[1]).toBe('    % ▲▼ ')                                          // the field empty, the block where a digit goes
  await keys(ui, '4')
  faces.push(await shown(ui))
  await keys(ui, '2')
  faces.push(await shown(ui))
  expect(faces[3]).toBe('42  % ▲▼ ')
  expect(calls.writes).toEqual([])                                                 // nothing kept yet
  await keys(ui, 'return')
  faces.push(await shown(ui))
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(42)])
  expect(faces.at(-1)).toBe(' 42 % ▲▼ ')
  expect(faces.map((f) => f.length)).toEqual(faces.map(() => BARE))               // the % and ▲ ▼ never move
  await keys(ui, '1', '2', '3', '4')                                                 // three digits at most
  expect(await shown(ui)).toBe('123 % ▲▼ ')
  await keys(ui, 'return')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(50)])            // kept within the box's range
})

test('no switch: the face starts at the number, Space and a click where the switch was do nothing', async ($, on) => {
  const { calls, clock } = stubs(on, [U])
  const ui = await opened($, 140)
  expect(await shown(ui)).not.toContain('[')
  await keys(ui, ' ')
  await clock.advance(400)
  expect([calls.writes, await shown(ui)]).toEqual([[], '  5 % ▲▼ '])
})

test('the edit: Escape drops it, letters are not taken, Backspace takes a digit back, ▲ ▼ step from it, leaving keeps it', async ($, on) => {
  const { calls, clock } = stubs(on, [U])
  const ui = await opened($, 140)
  await down(ui, AT)
  await keys(ui, '3', 'escape')
  await clock.advance(400)
  expect([calls.writes, await shown(ui)]).toEqual([[], '  5 % ▲▼ '])         // no post, the old value
  await down(ui, AT)
  await keys(ui, 'a', '1', 'x', '7', 'backspace', '8', '-', 'return')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(18)])
  await down(ui, AT)
  await keys(ui, '3', '0')
  await down(ui, TOP)                                                                 // ▲: a step from what is typed
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(31)])
  await down(ui, AT)
  await keys(ui, '2', '0')
  await down(ui, TOP + 1)
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', json(19)])
  await down(ui, AT)
  await keys(ui, '9')
  await ui.pointer({ type: 'leave', x: AT, y: 0, in: 'gate-box' })              // the pointer leaves the box: kept
  await clock.advance(400)
  expect([calls.writes.at(-1), await shown(ui)]).toEqual([[GATE + '.tmp', json(9)], '  9 % ▲▼ '])
  await down(ui, AT)
  await ui.pointer({ type: 'leave', x: AT, y: 0, in: 'gate-box' })              // nothing typed: nothing kept
  await clock.advance(400)
  expect(calls.writes.length).toBe(4)
})
