// The small pure pieces every card is built from: text fitting (rows/text.ts), PR segments (rows/prs.ts), the painted
// cells (paint.ts), the clock's words (text.ts) and the stored pause (pause.ts). No stubs.
import { expect, test } from 'claude-code/testing'
import type { Pr } from '../hooks/model.ts'
import { barCells, barParts, encode, paletteFor, PALETTES, spinCells } from '../hooks/paint.ts'
import { parsePause } from '../hooks/pause.ts'
import { chips, rowId, stateParts } from '../hooks/rows/prs.ts'
import { ago, fit, pad, segWidth, spread, T, widthOf, wrap } from '../hooks/rows/text.ts'
import { hhmm, pausedLine } from '../hooks/text.ts'

test('text: fit cuts with …, pad fills, wrap breaks at words, ago says how long in a few characters', () => {
  expect(fit('abcdef', 4)).toBe('abc…')
  expect(fit('abc', 4)).toBe('abc')
  expect(fit('abc', 0)).toBe('')
  expect(pad('ab', 4)).toBe('ab  ')
  expect(wrap('one two three four', 9)).toEqual(['one two', 'three', 'four'])
  expect(wrap('', 9)).toEqual([])
  expect([ago(40), ago(12 * 60), ago(3 * 3600), ago(2 * 86400)]).toEqual(['40s', '12m', '3h', '2d'])
})

test('widths: a button counts its keycap, a painted strip its columns; spread pushes the right part to the edge', () => {
  expect(segWidth({ btn: { key: 'k', label: 'go', press: 'x' } })).toBe(6)                           // [ go ]
  expect(segWidth({ btn: { key: 'k', label: 'go', press: 'x', plain: true } })).toBe(2)
  expect(segWidth({ btn: { key: 'k', label: 'go', press: 'x', plain: true, hotkey: 'g' } })).toBe(5)   // 1: go
  expect(segWidth({ paint: { key: 'b', kind: 'bar', columns: 12, parts: [], total: 1 }, alt: [] })).toBe(12)
  const row = spread([T('left')], [T('right')], 20)
  expect(widthOf(row)).toBe(20)
  expect(widthOf(spread([T('a'.repeat(30))], [T('b')], 20))).toBe(32)   // never less than one space between
})

test('a subtask\'s state splits into its word and its detail; a row\'s id is its key or key@repo', () => {
  expect(stateParts('waits merge · PR #353')).toEqual(['waits merge', '#353'])
  expect(stateParts('drafted · waits for #353')).toEqual(['drafted', 'waits for #353'])
  expect(stateParts('to do')).toEqual(['to do', ''])
  expect(rowId({ key: 'ABC-1' })).toBe('ABC-1')
  expect(rowId({ key: 'ABC-1', id: 'ABC-1@platform' })).toBe('ABC-1@platform')
})

test('PR chips: as many as fit, then +n', () => {
  const pr = (number: number): Pr => ({ number, url: 'https://github.example/acme/x/pull/' + number, state: 'OPEN', title: '', follow: false,
    ci: '', ci_state: '', ci_failed: [], ci_optional: 0, branch: '', base: '', status: '', tone: 'green', todo: '', approvals: 0, changes: 0, comments: 0, threads: 0 })
  const three = chips([pr(1), pr(22), pr(333)], 9, '')
  expect(three.width).toBeLessThan(10)
  expect(three.segs.map((s) => ('btn' in s ? s.btn.label : 't' in s ? s.t : '')).join('')).toBe('•#1 +2')
  expect(chips([pr(1)], 9, 'row-x-').segs.find((s) => 'btn' in s)).toEqual({ btn: { key: 'pr-row-x-1', label: '#1', press: 'url:' + pr(1).url, plain: true, dim: false } })
})

test('paint: the bar shares its columns by steps, a gradient each, the track after; the spinner turns; cells encode', () => {
  expect(barParts([{ tone: 'green', steps: 1 }, { tone: 'blue', steps: 1 }], 4, 8)).toEqual([{ tone: 'green', n: 2 }, { tone: 'blue', n: 2 }])
  const p = PALETTES.dark
  const cells = barCells([{ tone: 'green', steps: 2 }], 4, 6, p)
  expect(cells.length).toBe(6)
  expect(cells.map((c) => c[0]).join('')).toBe('━━━━━━')
  expect(cells[2]).toEqual(['━', p.green])                                // a part ends on its bright colour
  expect(cells.at(-1)).toEqual(['━', p.track])
  expect(spinCells(p, 0)[0]![0]).not.toBe(spinCells(p, 1)[0]![0])
  expect(paletteFor('light-daltonized')).toBe(PALETTES.light)
  expect(paletteFor('dark')).toBe(PALETTES.dark)
  const words = new Uint32Array(Uint8Array.from(atob(encode([['━', null]])), (c) => c.charCodeAt(0)).buffer)
  expect([...words]).toEqual(['━'.codePointAt(0), 0x01000000, 0x01000000])
})


test('the paused line names the time of the hand pause as HH:MM', () => {
  const at = new Date(2026, 10, 8, 7, 5).getTime()
  expect(hhmm(at)).toBe('07:05')
  expect(pausedLine(at)).toBe('Paused by you at 07:05')
})

test('the stored pause counts only with by: hand; an old auto-pause record without it is dropped', () => {
  expect(parsePause({ on: true, since: 5, by: 'hand' })).toEqual({ on: true, since: 5 })
  expect(parsePause({ on: true, since: 5 }).on).toBe(false)                  // 0.42.0 to 0.44.0's auto-pause
  for (const junk of [undefined, null, 'yes', 7, { on: 'true', by: 'hand' }, {}, { by: 'hand' }]) expect(parsePause(junk).on).toBe(false)
  expect(parsePause({ on: true, by: 'hand' }).since).toBe(0)
})
