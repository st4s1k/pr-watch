// The Usage card on a calm week: folded at first to "USAGE · 42.4 % · 2.4 % to spare · calendar 44.8 %", one click opens
// the chart and "Builds may use", kept across a reload; not calm, it is open (the maintainer, 2026-10-26: "Re-queue the
// folded card"). Under the calendar the week says "to spare" (an older state file says "behind").
import { expect, type Engine } from 'claude-code/testing'
import { test } from './test.ts'
import type { On } from 'claude-code'
import { paceWords, usageStatus } from '../hooks/components/Usage.tsx'
import { inFlow, textOf } from '../hooks/layout.ts'
import type { Usage } from '../hooks/model.ts'
import { SHIPPING } from './fixtures.ts'
import { board, clickTitle, find, fits, must, opened, said, start, stubs } from './kit.tsx'

const CALM: Usage = { ...SHIPPING.usage!, week: 42, week_used: 42.4, calendar: 44.8, pace: '2.4 % to spare', gate_points: 5 }
const AHEAD: Usage = { ...CALM, week: 50, week_used: 50.4, pace: '5.6 % ahead' }
const WITH = { ...SHIPPING, usage: CALM }
const status = (u: Usage, room?: number) => textOf({ type: 'Text', props: {}, children: usageStatus(u, room).map((s) => ('t' in s ? s.t : '')) } as never)

// $.store, kept in a plain object the test reads
function store(on: On, kept: Record<string, unknown>) {
  on('store.get', ($, e) => ({ value: kept[e.key] }) as never)
  on('store.set', ($, e) => {
    kept[e.key] = e.value
    return { value: undefined } as never
  })
  return kept
}
const rowsUnder = async (ui: Awaited<ReturnType<typeof opened>>, card: string) => inFlow((await ui.find({ key: 'w-' + card }))!.children[0] as never).length - 1

test('a calm week: one folded card with the week in its title line, no week row and no gate row', () => {
  const b = board(WITH, 95, { folded: ['usage-calm'] })           // folded at first (folds.ts)
  expect(said(must(b, 'usage-calm-h'))).toMatch(/^▸ USAGE {2}42\.4 % · 2\.4 % to spare · calendar 44\.8 % · up to the calendar/)
  expect(inFlow(must(b, 'usage-calm')).length).toBe(1)
  for (const row of ['week', 'u-gate', 'u-week']) expect([row, find(b, row)]).toEqual([row, undefined])
  expect(find(b, 'usage')).toBeUndefined()
})

test('a click on its title line opens it: the week chart and "Builds may use"; kept across a reload', async ($, on) => {
  const kept = store(on, {})
  stubs(on, [WITH], { ownStore: true })
  const ui = await opened($, 95)
  expect(await rowsUnder(ui, 'usage-calm')).toBe(0)
  await clickTitle(ui, 'usage-calm')
  expect(await rowsUnder(ui, 'usage-calm')).toBeGreaterThan(5)
  expect(await ui.find({ key: 'u-gate' })).toBeDefined()
  expect(kept.folds).toEqual({ 'usage-calm': false })
  await start($)                                                  // a reload: the choice comes back
  expect(await rowsUnder(ui, 'usage-calm')).toBeGreaterThan(5)
  await clickTitle(ui, 'usage-calm')
  expect(await rowsUnder(ui, 'usage-calm')).toBe(0)
})

test('not calm: the card is open, whatever "usage-calm" holds', () => {
  const b = board({ ...SHIPPING, usage: AHEAD }, 95, { folded: ['usage-calm'] })
  expect(inFlow(must(b, 'usage')).length).toBeGreaterThan(5)
  expect(find(b, 'usage-calm')).toBeUndefined()
  expect(said(must(b, 'usage-h'))).toMatch(/^▾ USAGE/)
  const shut = board({ ...SHIPPING, usage: AHEAD }, 95, { folded: ['usage'] })              // a click folds it, its words stay
  expect([inFlow(must(shut, 'usage')).length, said(must(shut, 'usage-h'))]).toEqual([1, expect.stringMatching(/^▸ USAGE {2}50\.4 % · 5\.6 % ahead/)])
})

test('"to spare" under the calendar, "ahead" over it, "on pace" as before; an older file says "behind"', () => {
  expect([paceWords(CALM), paceWords(AHEAD), paceWords({ ...CALM, pace: 'on pace' }), paceWords({ ...CALM, pace: '3 % behind' })])
    .toEqual(['2.4 % to spare', '5.6 % ahead', 'on pace', '3.0 % to spare'])
  expect(status(CALM)).toBe('42.4 % · 2.4 % to spare · calendar 44.8 % · up to the calendar · pause at 49.8 %')
})

test('the title line fits 80 columns: parts drop from the end, never squeezed', () => {
  expect(status(CALM, 30)).toBe('42.4 % · 2.4 % to spare')
  expect(status(CALM, 51)).toBe('42.4 % · 2.4 % to spare · calendar 44.8 %')
  for (const cols of [60, 80, 140]) fits(board(WITH, cols, { folded: ['usage-calm'] }), cols)
})
