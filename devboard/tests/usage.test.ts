// Usage and its gate: the box's presses written to gate.json (once, the latest, never stepping back), the switch, the
// week's bar with its marks (no off stretch: the gate keeps the week on pace to its end), the legend and the Gate row's
// words (on pace, how far ahead and when on pace again, from when no pause).
import { expect, test } from 'claude-code/testing'
import { gateWords } from '../hooks/components/Usage.tsx'
import { DOWN } from '../hooks/gatebox.tsx'
import { inFlow } from '../hooks/layout.ts'
import type { BoardData } from '../hooks/model.ts'
import { usageShape, usageText, weekTone } from '../hooks/usagebar.ts'
import { RUNNING, SHIPPING } from './fixtures.ts'
import { board, find, fits, GATE, has, must, opened, said, stubs, texts } from './kit.tsx'

test('the gate box: ▲ ▼, the arrow keys and typed digits change it, gate.json is written whole and the card follows', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'gate-box' }))?.type).toBe('Client')
  await has(ui, /^on pace( · no pause from Sun 20:00)?$/)                         // the Gate row, as it fits
  await has(ui, ' builds pause at 45 %')
  await ui.key({ key: 'up', in: 'gate-box' })
  await has(ui, ' builds pause at 46 %')                                            // at once
  expect(calls.writes).toEqual([])                                                  // the write a moment later
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', '{"points":6}']])
  expect(calls.runs.filter((a) => a[0] === '/bin/mv')).toEqual([['/bin/mv', '-f', GATE + '.tmp', GATE]])
  await has(ui, ' builds pause at 46 %')
  await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
  await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.length).toBe(2)                                               // two presses, one write
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":4}'])
  for (const k of ['2', '0', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":20}'])
  await has(ui, ' builds pause at 60 %')
  for (const k of ['9', '9', 'return']) await ui.key({ key: k, in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":50}'])     // 50 at most
  expect(calls.status.at(-1)).toMatch(/week 20 %$/)
})

test('the gate box: ten fast presses end where they should, and a late read with the old gate never steps it back', async ($, on) => {
  // progress.py answers with gate.json as it is when the read runs: 50 until a write lands, then what was written
  const at = (points: number): BoardData => ({ ...RUNNING, usage: { ...RUNNING.usage!, gate_points: points, calendar: 11 } })
  const { calls, clock } = stubs(on, (c) => at(c.writes.length ? JSON.parse(c.writes.at(-1)![1]).points : 50))
  const ui = await opened($, 140)
  const shown = async () => Number(((await ui.find({ key: 'gate-box' }))?.props.props as { points: number }).points)
  const seen = []
  for (let i = 0; i < 10; i++) {
    await ui.pointer({ type: 'down', x: DOWN, y: 0, button: 'left', in: 'gate-box' })
    if (i === 4) await $.command.run({ command: 'devboard', args: '' } as never)   // a read mid-run: it says 50
    await clock.advance(50)
    seen.push(await shown())
  }
  expect(seen).toEqual([49, 48, 47, 46, 45, 44, 43, 42, 41, 40])                    // never a step back
  await has(ui, ' builds pause at 51 %')
  await clock.advance(400)
  expect(calls.writes).toEqual([[GATE + '.tmp', '{"points":40}']])                  // one write, the last value
  await clock.advance(5000)                                                          // a read after the write: 40
  expect(await shown()).toBe(40)
  await has(ui, ' builds pause at 51 %')
})

test('the gate box: a write that fails says so, and the next read shows the gate as it is', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { mv: 'Permission denied' })
  const ui = await opened($, 140)
  await ui.key({ key: 'down', in: 'gate-box' })
  await has(ui, ' builds pause at 44 %')                                            // at once, before the write
  await clock.advance(400)
  expect(calls.toasts).toEqual(['Could not save the gate: Permission denied'])
  await clock.advance(5000)                                                          // the next read: 5, as on disk
  await has(ui, ' builds pause at 45 %')
})

test('the gate switch: off lets every build go, its mark gone, the number kept and still changeable', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...RUNNING, usage: { ...RUNNING.usage!, gate_points: 22 } }])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'down', x: 1, y: 0, button: 'left', in: 'gate-box' })     // the switch
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":22,"on":false}'])
  await has(ui, 'gate off: builds never pause')
  await has(ui, /never pause/)                                                   // the row's words, as they fit at 140
  expect(gateWords({ ...RUNNING.usage!, gate_points: 22, gate_on: false }, 99)).toBe('builds never pause')
  await ui.key({ key: 'down', in: 'gate-box' })
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":21,"on":false}'])
  await ui.key({ key: ' ', in: 'gate-box' })                                         // Space flips it back
  await clock.advance(400)
  expect(calls.writes.at(-1)).toEqual([GATE + '.tmp', '{"points":21}'])
  const u = { ...RUNNING.usage!, week: 20, calendar: 40, gate_points: 15, gate_on: false }
  expect(usageShape(u, 100).map((c) => c.role).filter((r) => /mark/.test(r))).toEqual([])        // no pause mark
  const legend = texts(must(board({ ...SHIPPING, usage: u }, 140), 'usage')).join('|')
  expect(legend).toMatch(/gate off: builds never pause/)
  expect(legend).not.toMatch(/builds pause at|no pause from/)
})

test('the Gate row: on pace, or how far ahead and when on pace again, and from when no pause; the words give, the box stays', () => {
  const u = { ...RUNNING.usage!, week: 45, calendar: 40, pace: '5 % ahead', gate_points: 0, gate_back: 'Thu 14:20', gate_opens: 'Sun 20:00' }
  expect(gateWords(u, 99)).toBe('5 % ahead · on pace again about Thu 14:20 · no pause from Sun 20:00')
  expect(gateWords(u, 45)).toBe('5 % ahead · on pace again about Thu 14:20')
  expect(gateWords(u, 20)).toBe('5 % ahead')
  expect(gateWords(u, 5)).toBe('')
  expect(gateWords({ ...u, gate_back: '' }, 99)).toBe('5 % ahead · no pause from Sun 20:00')   // the last 12 h come first
  expect(gateWords({ ...u, week: 38, pace: '2 % behind' }, 99)).toBe('on pace · no pause from Sun 20:00')
  expect(gateWords({ ...u, week: 42, pace: '2 % ahead', gate_points: 3 }, 99)).toBe('2 % ahead (3 % allowed) · no pause from Sun 20:00')
  expect(gateWords({ ...u, gate_free: true }, 99)).toBe("no pause in the week's last 12 h")
  const card = texts(must(board({ ...SHIPPING, usage: u }, 160), 'usage'))
  expect(card.join('|')).toMatch(/Gate   \|\s+\|5 % ahead\|/)                          // the row as the card's width lets it
  expect(card).toContain('builds pause past the calendar')                          // at 0 points the calendar is the line
  expect(card).toContain('no pause from Sun 20:00')
})

test("the week's last 12 h: no pause mark, and the legend and the Gate row say there is no pause", () => {
  const u = { ...RUNNING.usage!, week: 98, calendar: 95, pace: '3 % ahead', gate_points: 0, gate_free: true, gate_opens: '' }
  expect(usageShape({ ...u, gate_points: 2 }, 100).map((c) => c.role).includes('gatemark')).toBe(false)
  const card = texts(must(board({ ...SHIPPING, usage: u }, 160), 'usage')).join('|')
  expect(card).toMatch(/no pause in the week's last 12 h/)
  expect(card).not.toMatch(/builds pause/)
})

test('a high week mid-week still pauses: no off stretch, the pause mark where the line is; red once builds wait', () => {
  const u = { ...RUNNING.usage!, week: 90, calendar: 50, pace: '40 % ahead', gate_points: 15 }    // once: no pause from 85 %
  const roles = usageShape(u, 100).map((c) => c.role)
  expect(roles[65]).toBe('gatemark')
  expect(roles.filter((r) => !['used', 'tip', 'track', 'gatemark', 'calendar'].includes(r))).toEqual([])
  const tone = (pace: string, gate_points = 0) => weekTone({ ...u, pace, gate_points })
  expect([tone('on pace'), tone('1 % ahead'), tone('5 % ahead', 5), tone('6 % ahead', 5), tone('2 % behind')])
    .toEqual(['success', 'error', 'warning', 'error', 'success'])
})

test('the Gate row fits its card at every width, the other rows untouched', () => {
  for (const cols of [60, 80, 95, 110, 115, 120, 140, 160]) {
    for (const g of [{ gate_points: 50, calendar: 11 }, { gate_points: 15 }, { gate_points: 22, gate_on: false }, { gate_points: 5 },
      { gate_points: 0, gate_back: 'Thu 14:20' }, { gate_points: 0, gate_free: true, gate_opens: '' }]) {
      const d = { ...SHIPPING, usage: { ...SHIPPING.usage!, ...g, week: 43, pace: '3 % ahead' } }   // the card, not the calm line
      const b = board(d, cols)
      const card = must(b, 'usage')
      for (const line of inFlow(card)) fits(line, Number(card.props?.width) - 4)
      expect(find(must(b, 'w-usage'), 'gate-box')?.type).toBe('Client')            // the box is always there
      expect(said(must(b, 'u-resets'))).toMatch(/Mon 12 08:00$/)
    }
  }
})

test('the week bar: used, the calendar tick and the pause mark, and their legend entries', () => {
  const u = { ...RUNNING.usage!, week: 20, calendar: 40, gate_points: 15 }
  const roles = usageShape(u, 100).map((c) => c.role)
  expect(roles[55]).toBe('gatemark')
  expect(roles[40]).toBe('calendar')
  expect(roles.slice(0, 20).every((r) => r === 'used')).toBe(true)
  expect(roles.slice(56).every((r) => r === 'track')).toBe(true)                    // no off stretch
  expect(usageText(u, 20).map((x) => x.t).join('')).toBe('━━━━━━━━┃━━┇━━━━━━━━')
  const legend = texts(must(board({ ...SHIPPING, usage: u }, 140), 'usage')).join('|')
  expect(legend).toMatch(/┇\| builds pause at 55 %\|/)
  expect(legend).toMatch(/\|no pause from Sun 20:00\|/)
})
