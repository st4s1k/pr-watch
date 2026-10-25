// A lane is a card like the board's others (components/LaneGroup.tsx; the maintainer, 2026-10-25): its words on its title
// line, its buttons at the right end, and between them always a gap; words that do not fit drop whole parts from the end,
// never a cut word. The Tests heading is every lane's: the tests job's words are in its In flight.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { fitted } from '../hooks/components/LaneGroup.tsx'
import { FAILING } from './fixtures.ts'
import { board, must, said } from './kit.tsx'

const part = (t: string) => [{ t }]
const status = [part('stopped'), part('2 waiting'), part('0 done'), part('0 parked')]
  .flatMap((p, i) => (i ? [{ t: ' · ', d: true }, ...p] : p))
const text = (segs: { t: string }[]) => segs.map((s) => s.t).join('')

test('words that do not fit drop whole parts from the end, never a cut word', () => {
  expect(text(fitted('Tests', status, 80))).toBe('stopped · 2 waiting · 0 done · 0 parked')
  expect(text(fitted('Tests', status, 32))).toBe('stopped · 2 waiting')       // the title line is 2 + 5 + 2 + 28 = 37 > 32: the last parts go
  expect(text(fitted('Tests', status, 20))).toBe('stopped')
  for (const room of [12, 20, 28, 36, 44]) expect(text(fitted('Tests', status, room))).not.toMatch(/…| ·$/)
})

test('the Tests heading at 78 columns: no last run, whole, one gap before [ Pause ]', () => {
  const b = board(FAILING, 78)
  const line = said(must(b, 'group-tests-h'))
  expect(line).not.toMatch(/last run|failing/i)
  expect(line).toMatch(/^▾ TESTS  [a-z]+ · .*parked$/)
  expect(line.length).toBeLessThanOrEqual(74 - 18 - 1)                                  // the 74 inside, [ Pause ] [ Log ] 18, one gap
  expect(line).not.toContain('…')
})
