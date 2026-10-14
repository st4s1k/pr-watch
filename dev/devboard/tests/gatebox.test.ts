// The gate's box as an edit field (the maintainer, 2026-10-15: "all controls that have arrows for
// incrementing/decrementing numbers should be editable <editable number only> % ^v"): a click on the number starts an
// edit, digits only, three at most; Enter, the pointer leaving or ▲ ▼ keep it (▲ ▼ a step from it), Escape drops it;
// the box as wide whatever it shows, so the % and ▲ ▼ never move.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { DOWN, NUMBER, UP, WIDTH } from '../hooks/gatebox.tsx'
import { asNode, textOf } from '../hooks/layout.ts'
import { RUNNING } from './fixtures.ts'
import { GATE, opened, stubs, type Ui } from './kit.tsx'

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
  expect(faces[0]).toBe('[on]    5 % ▲▼ ')
  await down(ui, NUMBER + 1)
  faces.push(await shown(ui))
  expect(faces[1]).toBe('[on]      % ▲▼ ')                                          // the field empty, the block where a digit goes
  await keys(ui, '4')
  faces.push(await shown(ui))
  await keys(ui, '2')
  faces.push(await shown(ui))
  expect(faces[3]).toBe('[on]  42  % ▲▼ ')
  expect(calls.writes).toEqual([])                                                 // nothing kept yet
  await keys(ui, 'return')
  faces.push(await shown(ui))
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":42}'])
  expect(faces.at(-1)).toBe('[on]   42 % ▲▼ ')
  expect(faces.map((f) => f.length)).toEqual(faces.map(() => WIDTH))               // the % and ▲ ▼ never move
  await keys(ui, '1', '2', '3', '4')                                                 // three digits at most
  expect(await shown(ui)).toBe('[on]  123 % ▲▼ ')
  await keys(ui, 'return')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":50}'])            // kept within the box's range
})

test('the edit: Escape drops it, letters are not taken, Backspace takes a digit back, ▲ ▼ step from it, leaving keeps it', async ($, on) => {
  const { calls, clock } = stubs(on, [U])
  const ui = await opened($, 140)
  await down(ui, NUMBER)
  await keys(ui, '3', 'escape')
  await clock.advance(400)
  expect([calls.writes, await shown(ui)]).toEqual([[], '[on]    5 % ▲▼ '])         // no post, the old value
  await down(ui, NUMBER)
  await keys(ui, 'a', '1', 'x', '7', 'backspace', '8', '-', 'return')
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":18}'])
  await down(ui, NUMBER)
  await keys(ui, '3', '0')
  await down(ui, UP)                                                                 // ▲: a step from what is typed
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":31}'])
  await down(ui, NUMBER)
  await keys(ui, '2', '0')
  await down(ui, DOWN)
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":19}'])
  await down(ui, NUMBER)
  await keys(ui, '9')
  await ui.pointer({ type: 'leave', x: NUMBER, y: 0, in: 'gate-box' })              // the pointer leaves the box: kept
  await clock.advance(400)
  expect([calls.writes.at(-1), await shown(ui)]).toEqual([[GATE + '.tmp', '{"points":9}'], '[on]    9 % ▲▼ '])
  await down(ui, NUMBER)
  await ui.pointer({ type: 'leave', x: NUMBER, y: 0, in: 'gate-box' })              // nothing typed: nothing kept
  await clock.advance(400)
  expect(calls.writes.length).toBe(4)
})
